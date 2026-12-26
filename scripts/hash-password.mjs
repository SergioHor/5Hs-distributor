#!/usr/bin/env node
// Prints a password hash in the format the API stores and verifies:
//   pbkdf2-sha256$<iterations>$<salt hex>$<key hex>
// Usage: node scripts/hash-password.mjs 'the password'
// Must stay in sync with ITERATIONS / SALT_LEN / KEY_LEN in crates/shared/src/credentials.rs.
import { pbkdf2Sync, randomBytes } from "node:crypto";

const ITERATIONS = 100_000;
const password = process.argv[2];
if (!password) {
  console.error("usage: node scripts/hash-password.mjs <password>");
  process.exit(1);
}
const salt = randomBytes(16);
const key = pbkdf2Sync(password, salt, ITERATIONS, 32, "sha256");
console.log(`pbkdf2-sha256$${ITERATIONS}$${salt.toString("hex")}$${key.toString("hex")}`);
