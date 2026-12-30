use std::time::Duration;

use plugin_harness::{
   Api,
   Change,
   Method,
   scenario,
};

const fn quiet(muted: bool) -> Api {
   Api::GuildSettings {
      server: 700,
      muted,
      suppress_everyone: true,
   }
}

fn bulk_settings() -> Api {
   Api::Other {
      method: Method::Patch,
      path:   "/users/@me/guilds/settings".to_owned(),
   }
}

const NOW: Change = Change::Joined {
   server: 700,
   ago:    Duration::ZERO,
};

scenario!(mutes_a_server_the_account_just_joined, |app| {
   app.reply(quiet(true), 200);
   app.change(Change::SignedIn);

   app.change(NOW);
   // Discord sends a server again whenever it reconnects.
   app.change(NOW);

   assert_eq!(app.requests(), [quiet(true)]);
});

scenario!(leaves_a_server_joined_long_ago, |app| {
   app.change(Change::SignedIn);

   app.change(Change::Joined {
      server: 700,
      ago:    Duration::from_secs(86_400),
   });

   assert_eq!(app.requests(), []);
});

scenario!(leaves_a_new_server_loud_when_set_to, |app| {
   app.reply(quiet(false), 200);
   app.setting("guild").switch(false);
   app.change(Change::SignedIn);

   app.change(NOW);

   assert_eq!(app.requests(), [quiet(false)]);
});

scenario!(leaves_a_server_the_account_was_already_in, |app| {
   let server = app.server();
   app.restart();
   app.change(Change::SignedIn);

   app.change(Change::Joined {
      server: server.id(),
      ago:    Duration::ZERO,
   });

   assert_eq!(app.requests(), []);
});

scenario!(tries_again_when_discord_refuses_the_mute, |app| {
   app.reply(quiet(true), 500);
   app.change(Change::SignedIn);
   app.change(NOW);

   app.reply(quiet(true), 200);
   app.change(NOW);
   app.change(NOW);

   assert_eq!(app.requests(), [quiet(true), quiet(true)]);
});

scenario!(lets_everyone_pings_through_when_set_to, |app| {
   let loud = Api::GuildSettings {
      server:            700,
      muted:             true,
      suppress_everyone: false,
   };
   app.reply(loud.clone(), 200);
   app.setting("everyone").switch(false);
   app.change(Change::SignedIn);

   app.change(NOW);

   assert_eq!(app.requests(), [loud]);
});

scenario!(sends_nothing_with_every_setting_off, |app| {
   for key in ["guild", "everyone", "role", "highlights", "events"] {
      app.setting(key).switch(false);
   }
   app.change(Change::SignedIn);

   app.change(NOW);

   assert_eq!(app.requests(), []);
});

scenario!(bulk_applies_only_enabled_options_after_confirm, |app| {
   let first = app.server();
   let second = app.server();
   app.restart();

   for key in ["guild", "role", "highlights", "events"] {
      app.setting(key).switch(false);
   }
   app.reply(bulk_settings(), 200);

   // First press arms confirmation without sending a request.
   app.setting("applyExisting").press();
   assert!(app.requests().is_empty());
   assert_eq!(
      app.setting("applyExisting").title(),
      "Press again to apply to 2 servers"
   );

   // Second press sends one bulk PATCH containing only the enabled switch.
   app.setting("applyExisting").press();
   assert_eq!(app.requests(), [bulk_settings()]);
   assert_eq!(
      app.setting("applyExisting").title(),
      "Apply to existing servers"
   );
   assert_eq!(app.toasts(), ["Applied settings to 2 servers"]);

   let raw = app.raw_requests();
   assert_eq!(raw.len(), 1);
   let body: serde_json::Value =
      serde_json::from_slice(&raw[0].body).expect("bulk payload is valid JSON");
   let guilds = body["guilds"].as_object().expect("guilds map");
   assert_eq!(guilds.len(), 2);
   for server in [first, second] {
      let entry = guilds[&server.id().to_string()]
         .as_object()
         .expect("server patch object");
      assert_eq!(entry.len(), 1);
      assert_eq!(entry["suppress_everyone"], true);
   }
});

scenario!(
   bulk_apply_resets_confirm_on_change_and_reports_errors,
   |app| {
      let _server = app.server();
      app.restart();

      // Arming confirmation then changing a setting disarms it.
      app.setting("applyExisting").press();
      assert_eq!(
         app.setting("applyExisting").title(),
         "Press again to apply to 1 server"
      );
      app.setting("highlights").switch(false);
      assert_eq!(
         app.setting("applyExisting").title(),
         "Apply to existing servers"
      );

      app.reply(bulk_settings(), 429);
      app.setting("applyExisting").press();
      app.setting("applyExisting").press();

      assert_eq!(app.requests(), [bulk_settings()]);
      assert_eq!(app.toasts(), ["Failed to apply settings (HTTP 429)"]);
   }
);

scenario!(bulk_apply_reports_when_no_options_enabled, |app| {
   let _server = app.server();
   app.restart();

   for key in ["guild", "everyone", "role", "highlights", "events"] {
      app.setting(key).switch(false);
   }
   app.setting("applyExisting").press();

   assert!(app.requests().is_empty());
   assert_eq!(app.toasts(), ["No options enabled to apply"]);
});
