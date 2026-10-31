#!/bin/sh
set -u
name="ssp_test_$(od -An -N16 -tx1 /dev/urandom | tr -d ' \n')"
data="$SSP_HOME/target/e2e-data/$name"
psql "$SSP_TEST_DATABASE_URL" -qc "create database $name" || exit 1
cleanup() {
  psql "$SSP_TEST_DATABASE_URL" -qc "drop database if exists $name with (force)"
  rm -rf "$data"
}
trap cleanup EXIT
child=
trap '[ -n "$child" ] && kill -TERM "$child" 2>/dev/null' TERM INT
mkdir -p "$data"
SSP_DATABASE_URL="${SSP_TEST_DATABASE_URL%/*}/$name" SSP_APP_DATA_DIR="$data" "$SSP_HOME/target/debug/ssp-app" &
child=$!
wait "$child"
wait "$child"
