alter table users alter column email set default ('unbound-' || gen_random_uuid());
