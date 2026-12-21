
UI that belongs to its product
Brief first

Write 4 to 6 lines before any JSX:

User and job: who is here, what they came to do, how often.
Feel: drawn from the subject's own world, not "clean and modern".
Colour: 4 to 6 named values, with light and dark if supported.
Type: one or two deliberately chosen families and a scale.
Layout: which element dominates, and how dense.
Signature: the one memorable, useful thing.

If the brief would suit any other product equally well, rewrite it.

Match the genre

An operations tool used all day wants density, alignment, keyboard shortcuts and quiet colour. A marketing page wants a strong point of view. A consumer app wants large targets and clear flow. Do not put a landing page hero on a dashboard.

Defaults to reject unless the brief asks for them
Purple or blue-violet gradients, gradient headline text, glowing blobs, glassmorphism.
Cream with a serif and terracotta; near-black with one acid accent.
Centred hero, two buttons, then three identical icon cards.
A grid of four stat cards as the automatic dashboard.
One radius and one soft shadow on everything; cards inside cards.
Emoji as icons; sparkle icons for "smart" features.
Tracked all-caps eyebrows, decorative 01/02/03, one accented word in a headline.
Fade-up on every section, hover lift on every card.
"Supercharge your workflow", "Seamless", "Welcome back!" filler.

Banning one default is not a licence for its nearest substitute. Every choice should trace to the brief.

Build
Tokens live in one place. No raw hex or arbitrary pixel values in components.
Name tokens by role (--surface-raised, --text-muted).
Create hierarchy with size, weight, spacing and alignment before borders and boxes.
Use a table for tabular data, a list for lists. Not everything is a card.
Variants are a typed union, not a pile of booleans or open-ended className overrides.
Use the project's accessible primitives for dialogs, menus and comboboxes.
States are the design

Design pending, empty, error, partial, long-content and success. An empty state says what to do next. An error says what happened and how to recover. A button label names its action ("Send invoice", not "Submit").

Check

Test at 360px and wide, keyboard only, 200% zoom, and with the longest realistic strings. Body text contrast at least 4.5:1. Honour prefers-reduced-motion.