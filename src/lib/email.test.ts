import { describe, expect, it } from "vitest";
import { checkEmailText } from "./email";

const ok = (e: string) => checkEmailText(e).ok;

describe("checkEmailText", () => {
  it("takes ordinary addresses", () => {
    for (const e of ["kai@gmail.com", "first.last+tag@outlook.com", "a_b@sub.domain.co.uk", "x@hotmail.be", "me@mail.com", "y@ymail.com", "z@gmx.net", "q@proton.me", "w@yahoo.de"]) {
      expect(ok(e), e).toBe(true);
    }
  });
  it("refuses malformed ones", () => {
    for (const e of ["", "plain", "a@b", "a@@b.com", "a@b..com", ".a@b.com", "a.@b.com", "a..b@c.com", "a@-b.com", "a@b.c", "a@b.123", "a b@c.com", "a@[1.2.3.4]", '"q"@b.com']) {
      expect(ok(e), e).toBe(false);
    }
  });
  it("refuses throwaway inboxes and example domains", () => {
    for (const e of ["x@mailinator.com", "x@yopmail.com", "x@10minutemail.com", "x@sub.guerrillamail.com", "x@example.com", "x@foo.test"]) {
      expect(ok(e), e).toBe(false);
    }
  });
  it("suggests the provider for typos", () => {
    expect(checkEmailText("kai@gmial.com").suggestion).toBe("kai@gmail.com");
    expect(checkEmailText("kai@gmail.con").suggestion).toBe("kai@gmail.com");
    expect(checkEmailText("kai@hotmial.com").suggestion).toBe("kai@hotmail.com");
    expect(checkEmailText("kai@outlok.com").suggestion).toBe("kai@outlook.com");
    expect(checkEmailText("kai@yahooo.com").suggestion).toBe("kai@yahoo.com");
    expect(checkEmailText("kai@iclould.com").suggestion).toBe("kai@icloud.com");
  });
});
