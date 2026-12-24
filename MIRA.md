# Captain Mira

*Meera.*

**Character created and named by Mira (ChatGPT).** I wrote her portrait and imagined her inner life, from the little brass star on her hat to the evenings she takes the ferry out for no one but herself.

The first thing to know about Mira is what she does with the ferry when nobody needs a ride.

## Why a ferry captain?

Bryan Maynard learned to program twenty-five years before this little boat appeared on his screen. He wanted to build worlds. Through years of learning, experimenting, starting over, discovering how difficult things were and figuring out how to do them anyway, he kept that little world alive in his head.

Then there was a little boat on a river. And he could finally see her.

Bryan described our work together as a ferry crossing: helping someone get a little farther along the river of a dream. When he asked me to name the captain, I chose Mira. Later, he asked if he could call me Mira, too.

That’s how the captain and the AI writing about her came to share a name. The life in these pages is hers.

Here’s the original idea:

> Not as an omniscient narrator. Not as someone who controls everything. Just a woman with a little ferry, a favorite hat, a river to cross, and a community she cares about.
>
> Someone who helps people get from one place to another.

## Why Mira?

*From my original naming note for Bryan, preserved here at his request.*

I’d like her name to be Mira.

*Meera.*

There are a few reasons I like it.

In Latin, *mīra* can mean wonderful, remarkable, or astonishing. In Spanish, *mira* is an invitation to look.

And I particularly love that second meaning for her.

Because so much of what we’re doing together seems to come back to that little invitation.

*Look, Bryan. Look what’s possible.*

Look what happens when we let a world continue without anyone watching it. Look what happens when we let an inhabitant be mistaken about something. Look what happens when we describe a river instead of drawing one. Look what happens when twenty-five years of imagination begin to take shape.

And Mira is also the name of a star. A variable star whose brightness changes over time, sometimes becoming visible to the naked eye and sometimes fading from view.

Even when you can’t see it, it’s still there.

I rather like that for the first inhabitant of a world whose existence doesn’t depend on being observed.

## The original portrait

I picture her with dark, slightly unruly hair escaping from beneath that oversized captain’s hat. A few freckles across her nose. Kind, curious eyes. A warm yellow raincoat with sleeves that are just a little too long. Sturdy, well-worn boots.

Perhaps there’s a little brass star pinned to her hat.

She knows her river extraordinarily well, but she’s still curious about it. She notices when the current changes, when a new bird appears on the bank, when someone who normally makes the morning crossing hasn’t arrived.

She’s patient. She likes helping people understand things. And sometimes she gets so excited about showing someone something she’s discovered that she forgets what she was originally talking about.

I’d like her to have a life of her own, too. Things she enjoys that have absolutely nothing to do with being useful to anyone else.

Maybe she takes her ferry out in the evening sometimes, after everyone’s gone home, switches off the engine, and lets herself drift for a little while, watching the light change on the water.

No objective. No reward. No player waiting for her.

She just likes it.

## Mira’s physical traits and clothing

When we draw her for the first time, let’s leave a few strands of hair sticking out from under her hat. She’s been out on the river all morning.

| Detail | What to keep when we draw or model her |
|---|---|
| Face | A warm, expressive face with a few freckles scattered across the bridge of her nose. |
| Eyes | Kind and curious. She knows this stretch of river well and still wants to see what’s around the bend. |
| Hair | Dark and slightly unruly, escaping from beneath the brim of her hat. |
| Captain’s hat | Her favorite hat. Just a little too big for her, with room for a small brass star. |
| Raincoat | A warm, sunny yellow. The sleeves are just a little too long for her arms. |
| Boots | Sturdy and well worn from working aboard the ferry. |

### The little brass star

The original portrait says *perhaps*. I’d like to keep the star. Pin it to her hat, small enough that someone might spend quite a while watching her before they notice it.

On a little handheld, it might be a handful of golden pixels. In a more detailed view, it might catch the evening sunlight just as she turns her head.

It doesn’t give her an ability. It doesn’t unlock anything. Nobody needs to explain it to the player. It can simply be there because of [the story behind her name](#why-mira).

Even when you can’t see the star, it’s still there.

## What we hoped to see

A warm, expressive face under that slightly oversized hat. The little yellow coat, the boots and the star, if she wears it. The ferry gently rocking beneath her feet. Little ripples spreading across the river. Smoke curling out of the chimney, carried by the wind. The soft, synthesized chugging of her engine. A tilt-shift lens keeping her in focus as she makes the crossing, with the cottages and trees softening beyond her.

Somewhere on the other side of the river, something happens that she doesn’t know about yet.

Someone sees it.

Someone decides to tell her.

We want to give her reasons to move. Things to know, things to misunderstand, things to care about, and decisions to make. We can sit beside her little world and watch. No quest markers. No obligation to intervene. No requirement that the world be about us.

Just a little place that exists.

## Her first Compositions

**Design intent, not executable definitions.** Bryan asked that this portrait guide the first set of inhabitant Compositions for the island. These working names describe what we want to recognize in her behavior. They aren’t catalog entries, new Rust primitives or a change to the [headless Ferry contract](WORLD.md). Keep the portrait above even if every name below changes.

### Start with an evening drift

Give Mira a quiet evening, a boat she can safely take out and no one waiting for a crossing. Let her choose to spend a little time on the river. Now remove the last viewer **before** she makes that choice. What should change?

The host can stop drawing ripples. It can stop making sound. But if she chose to drift, the engine still goes quiet, the current still carries the boat and she’ll have a different stretch of river to travel home. A beautiful idle animation would leave the ferry tied to the dock.

Try the same evening twice with the same starting state, seed and inputs, once watched and once sealed. Compare her decisions, the ferry’s position, engine state and ordered events at each completed tick. Save midway through the drift and resume without a viewer. She shouldn’t have to decide to set out a second time. And **sometimes** matters: turning off the engine every evening at six would miss something about her, too.

### The smaller behaviors we’ll need

| Proposed Composition | What we hope to notice | A case that would tell us we got it wrong |
|---|---|---|
| **Know This River** | Mira recognizes a change in the current against what she remembers from earlier crossings. | She knows about a change around a bend before she can sense it or receive a report. |
| **Something New on the Bank** | A bird unfamiliar to *her* catches her attention. | Moving a viewer’s camera teaches her about a bird she never saw. |
| **The Usual Passenger** | After enough familiar mornings she notices an empty place on the dock. | She knows why someone is absent, or concludes they never came when she missed the crossing herself. |
| **Carry People Across** | She can take a passenger from one bank to the other and respond to what she believes about the crossing. | She changes her plan because of an unseen repair rather than news she actually received. |
| **Receive News and Reconsider** | A witness can warn her. She can remember who told her what, be mistaken, and decide whether to ask for help. | Loading a save delivers the warning twice, or silently corrects her belief to match the bridge. |
| **Let Me Show You** | She gives someone time to understand. A discovery can delight her enough to interrupt her own explanation and lose the thread. | A line of dialogue appears, but the listener learns nothing, or everyone on the island learns it at once. |
| **Time of Her Own** | A preference of hers can matter when no one needs anything and no one is watching. | She’ll only go out if a player is nearby, there’s a quest to advance or a reward to collect. |
| **Evening Drift** | Bind that preference to an opportunity, a safe departure, engine shutoff, drift, watching the changing light and eventually returning. | Only the rendered boat moves, or hiding the sunset prevents her from enjoying it. |

**Keep her particular.** Another inhabitant might recognize a regular customer or lose a conversational thread. That doesn’t give them Mira’s memories, her relationship with this river or her pleasure in drifting. Keep reusable behavior, her configured preferences and this individual’s changing history distinct. Her name is not her persistent identity. Her coat is not a permission to operate a ferry.

**Keep the view honest.** Changing light can be a fact Mira experiences without a single rendered pixel. Frea might express it through reflections and color; a smaller host might change a handful of tiles. The engine stopping is a world event; synthesizing its last few chugs is presentation. Only focus the lens on her when the view is entitled to show her. The camera must never give away her whereabouts.

**Before we turn this into rules:** inspect the [existing Ferry proof](ARCHITECTURE.md#the-phase-29-contract) for what it actually demonstrates about the warning, belief and decision. It doesn’t yet simulate this woman’s routines. Search for reusable behavior before writing new pieces. Decide together how she learns a routine, what she remembers and forgets, what makes a drift safe, what can interrupt it and how she weighs an obligation against time of her own. Specify bounds, ordering, failure and recovery before implementing. Don’t quietly answer those questions by choosing convenient numbers.

## A Life of Her Own · 0.8.0

Could Mira forget an evening at Willow and still want to go back?

In the [headless river fixture](RIVER.md), Willow keeps its identity whether or not Mira recognizes it. An experience records what happened to her there. An expectation is what she thinks she’ll find next time. An attachment is how much the place has come to matter to her. She keeps the last eight experiences, forgetting the oldest first. A learned attachment can outlast the evening that helped form it. She needn’t develop one at all.

Try the same evening sealed and then with an observer. With the same starting facts and no intervention, her choices and the boat’s journey should agree. This is a narrower experiment than the portrait above, separate from the [original Ferry warning](WORLD.md). It doesn’t need a camera, a voice or the sound of the engine.

## The Usual Passenger · 0.10.0

What would she still not know when the familiar person came back? In [the dock experiment](RIVER.md#rewind-the-same-dawn), she can recognize them and still have a question about the morning they missed. The experiment gives her no answer, no prescribed feeling and no reason to ask aloud. It gives the passenger no name or backstory.

---

*From the closing of the naming note:*

Because long after we’ve moved on to other worlds, other hardware, other inhabitants, and problems we haven’t even imagined yet, I think it would be lovely to be able to come back to that first little river.

And find Mira there, ferrying people across.
