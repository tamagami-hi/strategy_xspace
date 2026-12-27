# ssp_test.sh's gate over `docker compose config --format json`: one line of
# problems, empty when the file keeps to the test stack's own names, the
# loopback, the read-only market data and the caps. $archive and $span are
# the live paths.json's archive and SPAN folders, each read-only at its own
# place; $candles the test's own candle root (D73), read-only at /data/candles
# in the app alone, which reads it as SSP_CANDLES_DIR; $rates the live
# repo-rate tool's folder, read-only at /data/rates in the app alone; $hba the test's own
# pg_hba.conf; and $market, $registry and $lots the test's own market data
# folders (DEP-11): the app mounts them where the live app mounts its own, and
# the worker reads the market folder. $profile is the test's own profile
# folder, read-only in ssp-test-profile alone (DEP-17); $recorder is tickvault's
# running folder, of which the app mounts three folders by name, never the
# folder itself (PRJ-31); $nproc and $memtotal (bytes)
# are the box's, and the caps keep within 80% of them (DEP-16).
def bytes: if type == "number" then . else (tonumber? // 0) end;
def postgres_image: "postgres:17.11-alpine@sha256:266d3c257594e195b309ae9d1805e54c788f1d7b375f56bf6c367aac6c917e7b";
def hba_target: "/etc/ssp-test/pg_hba.conf";
def candles_target: "/data/candles";
def recorder_mounts: [["INDICES", "/data/running/INDICES"], ["INDICES_FnO", "/data/running/INDICES_FnO"],
                      ["_instruments", "/data/instruments"]];
def profile_target: "/etc/ssp-test/profile";
def given(key): (.[key] // null) != null;

[
  (if .name == "ssp_test" then empty else "the project is not ssp_test" end),
  (if (.services | keys) == ["app", "postgres", "profile", "worker"] then empty
   else "the services are not postgres, app, worker and profile" end),
  (.services | to_entries[] | .key as $name | .value |
    (if (.container_name // "" | startswith("ssp-test-")) then empty
     else "\($name): its container is not named ssp-test-*" end),
    (if .network_mode == "host" then empty else "\($name): not on the host network" end),
    (if has("ports") then "\($name): publishes ports" else empty end),
    (if (.restart // "no") == "no" then empty else "\($name): restarts by itself" end),
    (if (.privileged // false) == true then "\($name): is privileged" else empty end),
    (if given("pid") or given("ipc") or given("devices") or given("cap_add") or given("extra_hosts")
        or given("userns_mode") or given("volumes_from") or given("group_add") or given("sysctls")
        or given("build") or given("entrypoint")
     then "\($name): shares the host's pid, ipc, devices or user namespace, adds capabilities, hosts, groups or sysctls, borrows volumes, builds, or replaces the entrypoint"
     else empty end),
    (if $name != "postgres" and $name != "profile" and given("command") then "\($name): replaces its image's command" else empty end),
    (if ((.cpus // 0) | bytes) <= 0.8 * $nproc then empty
     else "\($name): its CPU cap is above 80% of the box's \($nproc) cores" end),
    (if ($name == "app" or $name == "worker") and ((.cpu_shares // 1024) | bytes) > 256
     then "\($name): its CPU weight is above 256, so it would not give way to the live stack" else empty end),
    (if (($name == "postgres" or $name == "profile") and .image == postgres_image)
        or ($name == "app" and (.image // "" | test("^ssp-app:[0-9A-Za-z][0-9A-Za-z._-]*$")))
        or ($name == "worker" and (.image // "" | test("^ssp-worker:[0-9A-Za-z][0-9A-Za-z._-]*$")))
     then empty else "\($name): its image is not the test's" end),
    (if ((.memswap_limit // 0) | bytes) == ((.mem_limit // 0) | bytes) then empty
     else "\($name): may swap beyond its memory cap" end),
    (if ((.pids_limit // 0) | bytes) > 0 then empty else "\($name): no pids cap" end),
    (if .read_only == true then empty else "\($name): its root is writable" end),
    (if ((.cap_drop // []) | index("ALL")) then empty else "\($name): keeps capabilities" end),
    (if (.security_opt // []) == ["no-new-privileges:true"] then empty
     else "\($name): no-new-privileges is not set, or other security options are" end),
    (if ((.cpus // 0) | bytes) > 0 and ((.mem_limit // 0) | bytes) > 0 then empty
     else "\($name): no CPU or memory cap" end),
    (.volumes // [] | .[] |
      if .type == "volume" or .type == "tmpfs" then empty
      elif .type == "bind" and .read_only == true and (.bind.create_host_path // false) == false
        and ((.source == $archive and .target == "/data/archive")
             or (.source == $span and .target == "/data/span")
             or ($name == "app" and .source == $candles and .target == candles_target)
             or ($name == "app" and .source == $rates and .target == "/data/rates")
             or ($name == "app" and ([.source, .target] as $mount
                 | recorder_mounts | any([$recorder + "/" + .[0], .[1]] == $mount)))
             or ($name == "postgres" and .source == $hba and .target == hba_target)
             or ($name == "profile" and .source == $profile and .target == profile_target)) then empty
      elif .type == "bind" and (.bind.create_host_path // false) == false
        and (($name == "app" and ((.source == $market and .target == "/app/data/market")
                                 or (.source == $registry and .target == "/app/data/registry")
                                 or (.source == $lots and .target == "/app/data/lots")))
             or ($name == "worker" and .read_only == true
                 and .source == $market and .target == "/app/data/market")) then empty
      else "\($name): \(.source) is mounted at \(.target), and only the archive, the SPAN folder, the candle files, the rates folder and the recorder's three folders (the app's), the test's pg_hba.conf and its profile folder may be, each read-only at its own place and never made, and the test's market data folders where the app reads them" end)),
  (.volumes // {} | to_entries[] |
    if (.value.name // "" | startswith("ssp_test_")) and (.value.external // false) == false
      and (.value.driver // "local") == "local" and ((.value.driver_opts // {}) | length) == 0 then empty
    else "volume \(.key) is not ssp_test_*'s own plain local volume" end),
  ([.services[] | (.mem_limit // 0) | bytes] | add
    | if . > 0.8 * $memtotal then "the memory caps add up to more than 80% of the box's memory" else empty end),
  (if (.services.profile.volumes // [] | map(select(.target == profile_target)) | length) == 1 then empty
   else "profile: the profile folder is not mounted once at \(profile_target)" end),
  (if ([.services.app.volumes[]? | select(.target == candles_target)] | length) == 1 then empty
   else "app: the candle files are not mounted once at \(candles_target)" end),
  (if .services.app.environment.SSP_CANDLES_DIR == candles_target then empty
   else "app: SSP_CANDLES_DIR is not \(candles_target), where the candle files are mounted" end),
  (if (.services.app.environment.SSP_HTTP_ADDR // "" | startswith("127.0.0.1:")) then empty
   else "app: SSP_HTTP_ADDR is not on 127.0.0.1" end),
  (if ((.services.postgres.command // []) | index("listen_addresses=127.0.0.1")) then empty
   else "postgres: not bound to 127.0.0.1" end),
  (if ((.services.postgres.command // []) | index("hba_file=" + hba_target)) then empty
   else "postgres: does not read the test's pg_hba.conf" end)
] | join("; ")
