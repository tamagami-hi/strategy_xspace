# ssp_test.sh's gate over `docker compose config --format json`: one line of
# problems, empty when the file keeps to the test stack's own names, the
# loopback, the read-only market data and the caps. $archive and $span are
# the live paths.json's archive and SPAN folders.
def bytes: if type == "number" then . else (tonumber? // 0) end;
def gib: 1073741824;

[
  (if .name == "ssp_test" then empty else "the project is not ssp_test" end),
  (.services | to_entries[] | .key as $name | .value |
    (if (.container_name // "" | startswith("ssp-test-")) then empty
     else "\($name): its container is not named ssp-test-*" end),
    (if .network_mode == "host" then empty else "\($name): not on the host network" end),
    (if has("ports") then "\($name): publishes ports" else empty end),
    (if .read_only == true then empty else "\($name): its root is writable" end),
    (if ((.cap_drop // []) | index("ALL")) then empty else "\($name): keeps capabilities" end),
    (if ((.security_opt // []) | index("no-new-privileges:true")) then empty
     else "\($name): no-new-privileges is not set" end),
    (if ((.cpus // 0) | bytes) > 0 and ((.mem_limit // 0) | bytes) > 0 then empty
     else "\($name): no CPU or memory cap" end),
    (.volumes // [] | .[] |
      if .type == "volume" or .type == "tmpfs" then empty
      elif .type == "bind" and .read_only == true and (.bind.create_host_path // false) == false
        and (.source == $archive or .source == $span) then empty
      else "\($name): \(.source) is mounted, and only the archive and SPAN folders may be, read-only and never made" end)),
  (.volumes // {} | to_entries[] |
    if (.value.name // "" | startswith("ssp_test_")) and (.value.external // false) == false then empty
    else "volume \(.key) is not ssp_test_*'s own" end),
  ([.services[] | (.cpus // 0) | bytes] | add | if . > 4 then "the caps add up to more than 4 cores" else empty end),
  ([.services[] | (.mem_limit // 0) | bytes] | add
    | if . > 6.5 * gib then "the caps add up to more than 6.5 GiB" else empty end),
  (if (.services.app.environment.SSP_HTTP_ADDR // "" | startswith("127.0.0.1:")) then empty
   else "app: SSP_HTTP_ADDR is not on 127.0.0.1" end),
  (if ((.services.postgres.command // []) | index("listen_addresses=127.0.0.1")) then empty
   else "postgres: not bound to 127.0.0.1" end)
] | join("; ")
