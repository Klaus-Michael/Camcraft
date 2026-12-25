## #8391 - The donation link is Ko-fi

**Decided:** the Donate button, the README and the FAQ open https://ko-fi.com/camcraft. The FAQ says "donation on Ko-fi", without "one-time".

**Why:** the maintainer moved the donation page. `.github/FUNDING.yml` names Ko-fi already.

**Dropped:** the Stripe link as a second choice: one link, in one constant (`DONATION_URL`), as #2385 decided.

**Cost to change later:** one constant, its test and two text lines.

**Test (#8393):** `donate_link_matches_the_published_project_funding_link` reads the page name of the `ko_fi:` line in `FUNDING.yml`, because that file holds a name and no address.
