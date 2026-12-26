// What the cards show. All of it is made up: the orchestrator is a demo
// of a UI design, and nothing here is read from a document, an inbox,
// or a calendar, or stands for a real person or organization.

/** How much a chip stands out: `attention` for what waits for the user,
 * `done` for what needs nothing more. */
export type Tone = "neutral" | "attention" | "done";

/** A short status in a rounded rectangle. */
export interface Chip {
  readonly text: string;
  readonly tone: Tone;
}

/** One row of a section. */
export interface Item {
  /** What the row begins with, such as a time or a day. */
  readonly lead?: string;
  readonly title: string;
  readonly detail: string;
  readonly chip?: Chip;
}

/** A titled list on a card. */
export interface Section {
  readonly title: string;
  readonly items: readonly Item[];
}

/** How far some work has come. */
export interface Progress {
  readonly label: string;
  /** From 0 to 1. */
  readonly done: number;
  readonly note: string;
}

/** A card: long-running work, and what it has produced so far. */
export interface CardData {
  readonly id: string;
  readonly title: string;
  readonly subtitle: string;
  readonly status: Chip;
  /** The card's color at its top left and at its bottom right. */
  readonly colors: readonly [number, number];
  /** What a minimized card says below its title: two short lines. */
  readonly summary: readonly [string, string];
  readonly progress?: Progress;
  readonly sections: readonly Section[];
  /** What the card's input field says while it is empty. */
  readonly placeholder: string;
}

function chip(text: string, tone: Tone = "neutral"): Chip {
  return { text, tone };
}

const RESEARCH: CardData = {
  id: "research",
  title: "Research",
  subtitle: "Battery aging in cold climates",
  placeholder: "Ask about this research\u{2026}",
  status: chip("Running, day 12"),
  colors: [0x4f46e5, 0x312e81],
  summary: ["23 of 36 papers", "1 step needs you"],
  progress: {
    label: "Literature review",
    done: 23 / 36,
    note: "23 of 36 papers read",
  },
  sections: [
    {
      title: "Findings",
      items: [
        {
          title: "Capacity loss doubles below \u{2212}10 \u{b0}C",
          detail: "Supported by 7 papers, 2 disagree",
          chip: chip("Strong", "done"),
        },
        {
          title: "Preheating recovers most of the range",
          detail: "4 field studies with small samples",
          chip: chip("Likely"),
        },
        {
          title: "Fast charging when cold ages cells",
          detail: "Mechanism: lithium plating",
          chip: chip("Strong", "done"),
        },
        {
          title: "Chemistry matters more than pack size",
          detail: "Two chemistries compared in 5 papers",
          chip: chip("Open"),
        },
      ],
    },
    {
      title: "Next steps",
      items: [
        {
          title: "Request the fleet dataset",
          detail: "Email drafted, waiting for approval",
          chip: chip("Approve", "attention"),
        },
        {
          title: "Read the 13 remaining papers",
          detail: "Queued, about 3 hours",
          chip: chip("Tonight"),
        },
        {
          title: "Draft the summary report",
          detail: "After the review is complete",
          chip: chip("Thursday"),
        },
      ],
    },
  ],
};

const CALENDAR: CardData = {
  id: "calendar",
  title: "Calendar",
  subtitle: "Today, 5 events",
  placeholder: "Add or move an event\u{2026}",
  status: chip("Next in 25 min", "attention"),
  colors: [0xdb2777, 0x831843],
  summary: ["Review at 10:30", "5 events today"],
  sections: [
    {
      title: "Today",
      items: [
        {
          lead: "09:00",
          title: "Stand-up",
          detail: "Team room, 15 min",
          chip: chip("Done", "done"),
        },
        {
          lead: "10:30",
          title: "Design review: card layout",
          detail: "Video call, 45 min",
          chip: chip("Next", "attention"),
        },
        {
          lead: "12:30",
          title: "Lunch with the reading group",
          detail: "Caf\u{e9} on the corner",
        },
        {
          lead: "15:00",
          title: "Dentist",
          detail: "Leave by 14:35",
          chip: chip("Reminder set"),
        },
        {
          lead: "17:30",
          title: "Pick up the parcel",
          detail: "The counter closes at 18:00",
        },
      ],
    },
    {
      title: "Tomorrow",
      items: [
        {
          lead: "09:30",
          title: "Quarterly planning",
          detail: "Agenda prepared from Notes",
          chip: chip("Prepared", "done"),
        },
        {
          lead: "14:00",
          title: "Flight check-in opens",
          detail: "For the trip to Lisbon",
        },
      ],
    },
  ],
};

const EMAIL: CardData = {
  id: "email",
  title: "Email",
  subtitle: "Monitoring 2 inboxes",
  placeholder: "Ask about your inboxes\u{2026}",
  status: chip("3 need approval", "attention"),
  colors: [0x0284c7, 0x0c4a6e],
  summary: ["3 await approval", "21 handled today"],
  sections: [
    {
      title: "Needs approval",
      items: [
        {
          title: "Reply to the landlord",
          detail: "Draft: confirms the repair on Friday",
          chip: chip("Approve", "attention"),
        },
        {
          title: "Decline the conference invitation",
          detail: "Draft: polite, suggests next year",
          chip: chip("Approve", "attention"),
        },
        {
          title: "Send the invoice for November",
          detail: "Attachment made from the timesheet",
          chip: chip("Approve", "attention"),
        },
      ],
    },
    {
      title: "Handled",
      items: [
        {
          title: "Meeting moved to 10:30",
          detail: "Calendar updated",
          chip: chip("Done", "done"),
        },
        {
          title: "Newsletter digests",
          detail: "14 archived, 2 summarized in Notes",
          chip: chip("Done", "done"),
        },
        {
          title: "Delivery notification",
          detail: "Added to Calendar: parcel pickup",
          chip: chip("Done", "done"),
        },
        {
          title: "Receipt from the bookshop",
          detail: "Filed under Expenses",
          chip: chip("Done", "done"),
        },
      ],
    },
  ],
};

const TRAVEL: CardData = {
  id: "travel",
  title: "Travel",
  subtitle: "Lisbon, 14 to 18 January",
  placeholder: "Ask about this trip\u{2026}",
  status: chip("Planning"),
  colors: [0x0d9488, 0x134e4a],
  summary: ["Lisbon, 14 Jan", "3 of 5 booked"],
  progress: { label: "Bookings", done: 3 / 5, note: "3 of 5 confirmed" },
  sections: [
    {
      title: "Itinerary",
      items: [
        {
          lead: "Thu",
          title: "Flight out, 07:40",
          detail: "Seat 14A, carry-on only",
          chip: chip("Booked", "done"),
        },
        {
          lead: "Thu",
          title: "Hotel in Alfama, 4 nights",
          detail: "Check-in from 15:00",
          chip: chip("Booked", "done"),
        },
        {
          lead: "Fri",
          title: "Tile museum and river walk",
          detail: "Tickets held until Friday",
          chip: chip("Confirm", "attention"),
        },
        {
          lead: "Sat",
          title: "Day trip to Sintra",
          detail: "Train at 09:10, return open",
          chip: chip("Planned"),
        },
        {
          lead: "Mon",
          title: "Flight home, 19:15",
          detail: "Seat 9C",
          chip: chip("Booked", "done"),
        },
      ],
    },
    {
      title: "Watching",
      items: [
        {
          title: "Fare for an earlier return",
          detail: "Checked every 6 hours",
          chip: chip("No change"),
        },
        {
          title: "Weather forecast",
          detail: "Rain likely on Saturday",
          chip: chip("Updated"),
        },
      ],
    },
  ],
};

const NOTES: CardData = {
  id: "notes",
  title: "Notes",
  subtitle: "Memory that every card shares",
  placeholder: "Search or add a note\u{2026}",
  status: chip("12 notes"),
  colors: [0xc2410c, 0x7c2d12],
  summary: ["12 notes, 3 new", "2 kept by agents"],
  sections: [
    {
      title: "Recent",
      items: [
        {
          title: "Ideas for the card layout",
          detail: "Edited an hour ago, 6 lines",
        },
        {
          title: "Questions for the landlord",
          detail: "Linked from Email",
          chip: chip("Linked"),
        },
        {
          title: "Reading list: battery papers",
          detail: "Kept up to date by Research",
          chip: chip("Automatic", "done"),
        },
        {
          title: "Packing list for Lisbon",
          detail: "Kept up to date by Travel",
          chip: chip("Automatic", "done"),
        },
      ],
    },
    {
      title: "Pinned",
      items: [
        {
          title: "Rules for agents",
          detail: "Ask before sending or paying",
          chip: chip("Policy", "attention"),
        },
        {
          title: "Weekly review template",
          detail: "Used every Friday",
        },
      ],
    },
  ],
};

/** The cards, in the order they are in at the start: the first is
 * maximized, and the others are in the column from the top. */
export const CARDS: readonly CardData[] = [
  RESEARCH,
  CALENDAR,
  EMAIL,
  TRAVEL,
  NOTES,
];

/** The card with ID `id`. Throws if there is none. */
export function cardOf(id: string): CardData {
  const card = CARDS.find((one) => one.id === id);
  if (!card) {
    throw new Error(`there is no card ${id}`);
  }
  return card;
}
