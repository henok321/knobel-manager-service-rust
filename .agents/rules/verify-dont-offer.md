---
description: "Run read-only checks instead of offering them"
condition:
  - "(?i)\\b(?:shall i|should i|(?:do you )?want me to|would you like me to)\\s+(?:(?:just|quickly|also|first|now|briefly|go ahead and)\\s+)?(?:check(?!\\s+in\\b)|verify|test|inspect|look (?:at|into)|(?:re-?)?run\\s+(?:\\S+\\s+){0,2}?`?(?:cargo\\s+)?(?:tests?|checks?|lints?|clippy|fmt|build|nextest|suite))\\b"
  - "(?i)\\b(?:soll ich|möchtest du,? dass ich)\\b(?!(?:[^.?!\\n]|\\.(?=\\S)){0,80}?\\b(?:schreiben|hinzufügen|einbauen|anlegen|ändern|anpassen|erweitern|vereinfachen|umbauen|fixen|beheben|löschen|deployen|ausrollen|mergen|pushen|committen|migrieren)\\b)(?:[^.?!\\n]|\\.(?=\\S)){0,80}?(?:überprüfen?|\\b(?:nachprüfen?|prüfen?|nachsehen?|nachschauen?|checken|checke|testen|teste|verifizieren|verifiziere))(?:\\s*[?.!,]|\\s+(?:ob|bevor|und)\\b)"
scope: "text"
interruptMode: prose-only
---

Do not offer a read-only check. Run the narrowest check your test budget allows now and report the result. Offering it costs the user a round trip.

Ask first only for writes, deployments, migrations, merges, deletions, or anything irreversible.
