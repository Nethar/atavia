// Jména osoby ve formuláři: hlavní jméno je vždy první, i když ho osoba uložené nemá.
import { test } from "node:test";
import assert from "node:assert/strict";
import { editableNames, emptyName } from "./edit.ts";

const birth = { ...emptyName("Birth"), surname: "Nováková" };
const primary = { ...emptyName(), given: "Marie", surname: "Dvořáková" };

test("osoba jen s rodným příjmením dostane prázdné hlavní jméno", () => {
  assert.deepEqual(editableNames([birth]), [emptyName(), birth]);
  assert.deepEqual(editableNames([]), [emptyName()]);
});

test("uložené hlavní jméno je první a nic se neztratí", () => {
  assert.deepEqual(editableNames([primary, birth]), [primary, birth]);
  assert.deepEqual(editableNames([birth, primary]), [primary, birth]);
});
