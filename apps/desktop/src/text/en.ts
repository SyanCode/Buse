import type { Text } from "./fr";

export const en: Text = {
  material: {
    pla: "PLA",
    plaMatte: "Matte PLA",
    plaSilk: "Silk PLA",
    petg: "PETG",
    petgHf: "PETG HF",
    tpu: "TPU",
  },
  moments: { prepare: "Prepare", print: "Print", follow: "Follow" },
  history: "History",
  guides: "Guides",
  preferences: "Settings",
  close: "Close",
  cancel: "Cancel",
  back: "Back",
  next: "Next",
  save: "Save",
  remove: "Delete",
  details: "See details",
  yes: "Yes",
  no: "No",
  simulated: "Simulated printer",

  printer: {
    none: "No printer",
    link: {
      connecting: "Connecting",
      online: "Connected",
      lost: "Connection lost",
      codeRefused: "Access code refused",
      wrongPrinter: "Another device at this address",
    },
    phase: (state) => {
      switch (state.phase.kind) {
        case "idle":
          return "Ready";
        case "preparing":
          return "Getting ready";
        case "printing":
          return "Printing";
        case "paused":
          return "Paused";
        case "finished":
          return "Print finished";
        case "failed":
          return "Print stopped";
        case "other":
          return `Unknown state (${state.phase.raw})`;
      }
    },
    nozzle: "Nozzle",
    bed: "Bed",
    target: (value) => `to ${value}`,
    layer: "Layer",
    light: "Light",
    lightOn: "Turn the light on",
    lightOff: "Turn the light off",
    error: (code) => `The printer reports error ${code}. Its screen shows the message.`,
    lost: "Connection lost. Buse keeps trying by itself.",
    neverHeard: "The printer does not answer. Check that it is on and on the same network.",
    lastKnown: (age) => `Last values received ${age}.`,
    ago: (seconds) => {
      if (seconds < 60) return `${Math.max(1, Math.round(seconds))} s ago`;
      if (seconds < 5400) return `${Math.round(seconds / 60)} min ago`;
      return `${Math.round(seconds / 3600)} h ago`;
    },
    codeRefused:
      "The printer refuses this code. It sometimes changes by itself: read it again on its screen, then type it here.",
    wrongPrinter: "The device at this address is not your printer. Buse did not send it the code.",
    enterCode: "Type the code",
    connectAgain: "Connect",
  },

  connect: {
    title: "Your printer",
    intro:
      "Buse looks for A1 mini printers turned on in your network. The access code is in the network settings of the printer.",
    searching: "Searching, about ten seconds",
    search: "Search again",
    found: "Printers found",
    nothing: "No printer found. You can type its address and serial number.",
    notA1Mini: "This is not an A1 mini",
    manual: "Type the address by hand",
    host: "IP address",
    serial: "Serial number",
    code: "Access code",
    codeHint: "Eight characters. It stays in the vault of your system, never in a file.",
    invalid: "The address, the serial number or the code does not have the right form.",
    connect: "Connect",
    demo: "Try with a simulated printer",
    demoHint: "Nothing is printed. Everything else works like the real thing.",
    leaveDemo: "Leave the simulation",
    forget: "Forget this printer",
    access: "What Buse can do",
    accessRead: "With the code alone: see the state and the camera.",
    accessFull:
      "To start, pause or stop: on the printer's screen, turn on LAN mode, then developer mode.",
    accessWarning:
      "Before you turn it on: the printer leaves the cloud, Bambu Handy no longer sees it, and the access code may change.",
    mode: {
      looksOn: "Developer mode looks on.",
      looksOff: "Developer mode looks off.",
      unknown: "The printer does not say whether developer mode is on.",
    },
  },

  engine: {
    title: "Slicing engine",
    intro:
      "Buse uses OrcaSlicer, a free program, to turn a model into layers. It stays a separate program.",
    ready: (version) => `OrcaSlicer ${version} is ready.`,
    other: "Buse uses your own OrcaSlicer. It may not have been tried with Buse.",
    missing: "OrcaSlicer is not installed yet.",
    install: (megabytes) =>
      megabytes ? `Download OrcaSlicer, ${megabytes} MB` : "Download OrcaSlicer",
    origin:
      "The file comes from the official OrcaSlicer page. Buse checks its fingerprint before opening it.",
    received: (received, total) => `${received} MB of ${total} MB`,
    unpacking: "Checking and installing",
    choose: "Use an existing installation",
    useOurs: "Go back to Buse's version",
    code: "See the code of OrcaSlicer",
    error: {
      notAvailable:
        "Buse cannot install OrcaSlicer on this system. Install it, then say where it is.",
      download: "The download failed. Check your connection, then try again.",
      altered: "The file received is not the expected one. Buse deleted it.",
      unpack: "The file is right, but the installation failed.",
    },
  },

  spools: {
    title: "Spool",
    all: "Your spools",
    mounted: "Mounted",
    mount: "Mount",
    choose: "Choose a spool",
    change: "Change",
    none: "No spool mounted",
    empty: "Add the spool that is on your printer. Buse sets the temperatures for it.",
    add: "Add a spool",
    edit: "Edit",
    addTitle: "New spool",
    editTitle: "Edit the spool",
    material: "Material",
    brand: "Brand",
    colorName: "Colour name",
    color: "Colour",
    transparent: "Transparent filament",
    remaining: "Weight left, in grams",
    left: (weight) => `${weight} left`,
    nozzle: "Nozzle temperature",
    nozzleDefault: (value) => `Automatic, ${value} °C`,
    nozzleRange: (min, max) => `Between ${min} and ${max} °C for this material.`,
    presets: [
      ["Orange", "F07522"],
      ["Red", "C8262C"],
      ["Yellow", "F2C230"],
      ["Green", "2F8A4C"],
      ["Blue", "1C55D6"],
      ["Black", "161616"],
      ["Grey", "8A8D8F"],
      ["White", "FFFFFF"],
    ],
    confirmRemove: (name) => `Delete the spool ${name}?`,
  },

  plate: {
    drop: "Drop an STL, 3MF or OBJ file",
    dropHere: "Drop the file here",
    open: "Open a file",
    add: "Add a part",
    clear: "Empty the plate",
    restore: "Bring back the previous parts",
    parts: "Parts",
    label: "Plate in 3D. The arrow keys move the chosen part, R turns it.",
    turn: "Turn",
    turnLabel: (axis) => `Turn 45° around ${axis}`,
    lay: "Lay on a face",
    layHint: "Click the face to lay on the plate.",
    duplicate: "Duplicate",
    scale: "Size",
    tooBig: (name) => `${name} goes past the plate.`,
    noGraphics: "The 3D view does not start on this computer. The rest works.",
    tooManyPlates: (count) => `This file holds ${count} plates.`,
    plateNumber: (index) => `Plate ${index}`,
    fromFile: (material, mounted) =>
      mounted
        ? `The file was prepared for ${material}. Buse keeps your spool: ${mounted}.`
        : `The file was prepared for ${material}.`,
    ignoredCode: "This file holds commands added by its author. Buse does not use them.",
    showCode: "Read these commands",
    ignoredParts: (count) =>
      count === 1
        ? "One cut-out or modifier of the file is ignored."
        : `${count} cut-outs or modifiers of the file are ignored.`,
    from: (site) => `Downloaded from ${site}`,
    licence:
      "Buse did not read the author or the licence. Look at the model's page before sharing it.",
  },

  quality: {
    title: "Quality",
    names: { fast: "Fast", normal: "Normal", strong: "Strong" },
    about: {
      fast: "0.24 mm layers. Less fine, quicker.",
      normal: "0.20 mm layers, 2 walls, 15% infill.",
      strong: "4 walls, 30% infill.",
    },
  },
  hold: {
    title: "Grip on the plate",
    auto: "Auto",
    autoAbout: "Adds a brim only if the part needs one.",
    brim: "Brim",
    brimAbout: "A few lines around the part, to remove afterwards.",
  },
  settings: {
    open: "All settings",
    title: "All settings",
    search: "Search a setting",
    changed: "Changed",
    common: "Common",
    others: "Other OrcaSlicer settings",
    nothing: "No setting matches.",
    fromFile: "from the file",
    byHand: "changed by you",
    undo: "Undo",
    usually: (value) => `usually ${value}`,
    count: (count) => (count === 1 ? "1 setting changed" : `${count} settings changed`),
    invalid: "This value is not accepted.",
    names: {
      layer_height: "Layer height, in mm",
      initial_layer_print_height: "First layer height, in mm",
      wall_loops: "Number of walls",
      top_shell_layers: "Solid top layers",
      bottom_shell_layers: "Solid bottom layers",
      sparse_infill_density: "Infill",
      sparse_infill_pattern: "Infill pattern",
      seam_position: "Seam position",
      enable_support: "Supports",
      support_type: "Kind of supports",
      support_threshold_angle: "Angle that needs a support, in degrees",
      support_on_build_plate_only: "Supports standing on the plate only",
      support_top_z_distance: "Gap between support and part, in mm",
      brim_type: "Brim",
      brim_width: "Brim width, in mm",
      elefant_foot_compensation: "Elephant foot correction, in mm",
      xy_hole_compensation: "Hole correction, in mm",
      xy_contour_compensation: "Outline correction, in mm",
      ironing_type: "Top smoothing",
      wall_generator: "Wall calculation",
      spiral_mode: "Vase mode",
      outer_wall_speed: "Visible wall speed, in mm/s",
      inner_wall_speed: "Inner wall speed, in mm/s",
      sparse_infill_speed: "Infill speed, in mm/s",
      initial_layer_speed: "First layer speed, in mm/s",
    },
    values: {
      grid: "Grid",
      gyroid: "Gyroid",
      cubic: "Cubic",
      adaptivecubic: "Adaptive cubic",
      honeycomb: "Honeycomb",
      triangles: "Triangles",
      line: "Lines",
      lightning: "Lightning",
      aligned: "Aligned",
      nearest: "Nearest",
      back: "At the back",
      random: "Random",
      "tree(auto)": "Tree",
      "normal(auto)": "Straight",
      auto_brim: "Auto",
      outer_only: "Around the part",
      no_brim: "None",
      "no ironing": "None",
      top: "Every top face",
      topmost: "The last face only",
      solid: "Every solid layer",
      classic: "Classic",
      arachne: "Variable width",
    },
  },

  slice: {
    start: "Slice",
    running: (seconds) => `Slicing, ${seconds} s`,
    time: "Time",
    weight: "Filament",
    height: "Height",
    temperatures: "Temperatures",
    temperaturesValue: (nozzle, bed) => `nozzle ${nozzle}, bed ${bed}`,
    estimate: "Time worked out by OrcaSlicer. The printer adds its warm-up.",
    failed: "Slicing failed.",
    log: "OrcaSlicer log",
    noLog: "OrcaSlicer wrote nothing.",
    error: (error) => {
      switch (error.kind) {
        case "setting":
          return `OrcaSlicer does not accept the value of the setting “${error.key}”.`;
        case "engine":
          return "OrcaSlicer does not start. Install it again from the settings.";
        case "tooBig":
          return "The part goes past the plate or the allowed height.";
        case "unreadable":
          return "OrcaSlicer does not understand this model. It may be damaged.";
        case "timedOut":
          return "Slicing took too long. Buse stopped it.";
        case "failed":
          return "OrcaSlicer stopped with an error.";
      }
    },
    overhangs: "Some of the part would print in mid-air.",
    addSupports: "Add supports",
    check: "Check before printing",
  },

  check: {
    title: "Before printing",
    nothing: "Nothing to print yet. Prepare a part and slice it.",
    goPrepare: "Go to Prepare",
    line: (check) => {
      switch (check.id) {
        case "printer":
          if (!check.online) return "The printer is not connected.";
          return check.free ? "The printer is ready." : "The printer is already busy.";
        case "access":
          return check.known
            ? "Developer mode looks off: the printer may refuse."
            : "Buse does not know whether the printer will accept the command.";
        case "filament":
          if (!check.spool) return "No spool is mounted.";
          return check.level === "ok"
            ? `Sliced for ${check.file}, at ${check.nozzle} °C.`
            : `The file is set for ${check.file} at ${check.nozzle} °C, your spool is ${check.spool} (${check.nozzleMin} to ${check.nozzleMax} °C).`;
        case "declared":
          if (check.level === "ok") return "The printer knows this spool.";
          return check.material
            ? `The printer remembers another spool: ${check.material}, in this colour.`
            : "The printer does not know which spool is mounted.";
        case "machine":
          if (check.level === "ok") return "File made for an A1 mini, 0.4 mm nozzle.";
          return check.nozzle
            ? `The file does not match this machine (${check.nozzle} mm nozzle).`
            : "The printer did not say which nozzle it has.";
        case "volume":
          return check.level === "ok" ? "The part fits on the plate." : "The part goes past the plate.";
        case "quantity":
          return check.level === "ok"
            ? "There is enough filament left."
            : `There may not be enough filament: ${Math.ceil(check.needed)} g needed, ${Math.floor(check.left)} g left.`;
        case "overhangs":
          return "Some of the part would print in mid-air.";
        case "rightSpool":
          return "Is this the spool on the printer?";
        case "flowing":
          return "Did plastic come out of the nozzle after loading?";
        case "emptyPlate":
          return "Is the plate empty, with nothing in the way?";
      }
    },
    help: {
      rightSpool: (spool) => `Look: ${spool}. The printer cannot see it.`,
      flowing: "Load the filament and look under the nozzle.",
      emptyPlate:
        "Remove the previous part, the tools and the objects around. Textured plate in place.",
    },
    declare: "Correct it on the printer",
    howToEnable: "How to turn it on",
    howToLoad: "Load a filament",
    noSupports: "Go on without supports, or add them in Prepare.",
    print: (time) => `Print, ${time}`,
    printSimulated: (time) => `Simulate the print, ${time}`,
    remaining: (count) =>
      count === 1 ? "Answer the last question." : `Answer the ${count} questions.`,
    blocked: "Correct what is crossed out to go on.",
    unattended: "Stay close: a print must not be left alone.",
    levels: { ok: "Good", warn: "Note", ask: "To confirm", block: "Blocks" },
  },

  launch: {
    sending: (percent) => `Sending the file, ${percent}%`,
    starting: "Start requested",
    notSent: "The file did not reach the printer. Nothing started.",
    changed: "Something changed while sending. Nothing started: check the list.",
    refused: (code) =>
      code === "0502-4007"
        ? "The printer refuses commands: its developer mode is off. Nothing started."
        : code
          ? `The printer refused to start, with code ${code}.`
          : "The printer refused to start.",
    unconfirmed:
      "The printer did not answer. Buse does not send the command again: look whether it started.",
    understood: "Understood",
  },

  follow: {
    nothing: "Nothing is printing.",
    nothingAbout: "A print started from Buse or elsewhere will show here.",
    remaining: "Time left",
    unknownTime: "Not known yet",
    endsAt: (time) => `Ends around ${time}`,
    layerOf: (layer, total) => `${layer} of ${total}`,
    printed: (done, total) => `${done} printed of ${total}`,
    ruler: "Printed height",
    pause: "Pause",
    resume: "Resume",
    stop: "Stop",
    stopTitle: "Stop the print?",
    stopAbout: "The part will stay unfinished. A stopped print cannot be resumed.",
    stopConfirm: "Stop the print",
    stopKeep: "Keep printing",
    asked: "Claude asks to stop.",
    sticks: "Does it stick?",
    sticksAbout: "The first two layers are done. Look at the picture: the print goes on.",
    sticksYes: "Go on",
    stopAsked: "Stop requested",
    elsewhere: "This print was not started from Buse.",
    ended: {
      running: "Printing",
      finished: "It is finished",
      failed: "The print failed",
      stopped: "Print stopped",
      unknown: "Print ended without Buse",
    },
    endedAbout: {
      running: "",
      finished: "Let the plate cool down, then remove the part.",
      failed: "The printer's screen says why. The guide “Nothing comes out” can help.",
      stopped: "Let it cool down, then remove what is left on the plate.",
      unknown: "Buse was not connected at the end. Look at the part to know whether it is finished.",
    },
    verdict: "The result",
    good: "Good",
    bad: "Failed",
    why: "Why?",
    done: "Put in the history",
  },

  camera: {
    label: "Picture from the printer's camera",
    waiting: "The camera is starting",
    none: "No picture. The printer is not connected.",
    error: "The camera does not answer. Buse keeps trying.",
    age: (age) => `Picture received ${age}`,
  },

  past: {
    empty: "No print yet. The first one will show here.",
    again: "Print again",
    againAbout: "Brings back the parts and the settings. Every check starts over.",
    forget: "Erase from the history",
    noPhoto: "No photo",
    stoppedAt: (layer, total) => `Layer ${layer} of ${total}`,
    status: {
      running: "Running",
      finished: "Finished",
      failed: "Failed",
      stopped: "Stopped",
      unknown: "End not seen",
    },
    change: (change) => `${change.key}: ${change.value}`,
  },

  prefs: {
    language: "Language",
    system: "Same as the system",
    theme: "Theme",
    themeSystem: "Same as the system",
    light: "Light",
    dark: "Dark",
    printer: "Printer",
    engine: "Slicing engine",
    browser: "Browser",
    browserAbout:
      "The extension adds “Open in Buse” to the right click on a link to a model. Buse must first allow your browser.",
    browserOn: "Allow the browser",
    browserOff: "Stop allowing",
    browserLinked: "Chrome, Edge and Firefox are allowed on this computer.",
    extensionSteps:
      "In Chrome or Edge, open the page of the extensions, turn on its developer mode, then choose “Load unpacked” and this folder:",
    browserFailed: "The program that links the browser is missing. Install Buse again.",
    assistant: "Claude",
    assistantAbout:
      "Claude can read the state and prepare a part. It can never start a print: you are the one who clicks.",
    assistantConfig: "To add to Claude's configuration:",
    assistantMissing: "The program that links Claude is missing. Install Buse again.",
    copy: "Copy",
    copied: "Copied",
    actions: "Allow actions",
    actionsAbout:
      "Pause, resume and light happen without asking you. Print and stop only open the confirmation screen.",
    journal: "Call log",
    journalAbout: "Every call from Claude or the browser is written here.",
    journalEmpty: "No call yet.",
    about: "About",
    version: (version) => `Buse ${version}`,
    checkUpdate: "Look for a new version",
    upToDate: "You have the latest published version.",
    newVersion: (version) => `Version ${version} is out.`,
    openRelease: "Open the download page",
    independent:
      "Buse is a free and independent project, with no link to Bambu Lab. The printer's name is only used to say what it works with.",
    source: "See the code of Buse",
    unattended: "A print must not be left alone.",
  },

  welcome: {
    title: "Welcome to Buse",
    safety:
      "A 3D printer heats above 200 °C and moves by itself. Stay within reach during a print.",
    safetyMore: "Keep the plate and the area around it clear. Buse will ask you every time.",
    understood: "I understand",
    later: "Later",
    finish: "Start",
    step: (step, total) => `Step ${step} of ${total}`,
  },

  guide: {
    title: "Guides",
    step: (step, total) => `${step} of ${total}`,
    done: "Done",
    state: "Printer",
    list: {
      load: {
        title: "Load a filament",
        steps: [
          "Cut the end of the filament at an angle.",
          "Put the spool on its holder, free to unwind.",
          "Push the filament through the tube up to the print head.",
          "On the printer's screen, start loading the filament.",
          "Look under the nozzle: plastic must flow.",
        ],
        question: "Did plastic come out of the nozzle?",
      },
      clean: {
        title: "Clean the plate",
        steps: [
          "Wait until the bed is cold.",
          "Remove the plate and bend it a little to loosen what is left.",
          "Wash it with warm water and dish soap.",
          "Dry it without touching the surface with your fingers.",
          "Put it back, well aligned on the bed.",
        ],
      },
      stuck: {
        title: "Nothing comes out",
        steps: [
          "Pause the print.",
          "Check that the spool turns and that the filament has no knot.",
          "Check that the filament reaches the head.",
          "Unload the filament, cut the damaged end, then load it again.",
          "If still nothing flows, the nozzle is probably clogged: follow the manufacturer's maintenance steps.",
        ],
        question: "Did plastic come out of the nozzle?",
      },
    },
  },

  failure: (failure) => {
    switch (failure.kind) {
      case "import":
        switch (failure.reason.kind) {
          case "notFound":
            return "This file cannot be found.";
          case "format":
            return ["step", "stp"].includes(failure.reason.extension)
              ? "Buse does not open STEP files yet. Export the part as STL or 3MF."
              : "Buse opens STL, 3MF and OBJ files.";
          case "alreadySliced":
            return "This file is already sliced. Buse needs the 3D model.";
          case "tooBig":
            return "This file is too heavy for Buse.";
          case "unreadable":
            return "This file is damaged or is not a 3D model.";
          case "empty":
            return "This file holds no part.";
        }
        break;
      case "refused":
        return failure.code === "0502-4007"
          ? "The printer refuses commands: its developer mode is off."
          : failure.code
            ? `The printer refused, with code ${failure.code}.`
            : "The printer refused the command.";
      case "notConnected":
        return "The printer is not connected.";
      case "unconfirmed":
        return "The printer did not answer. Look whether the command was followed.";
      case "blocked":
        return "A check blocks the print.";
      case "notAnswered":
        return "One question has no answer.";
      case "expired":
        return "Something changed. Read the list again, then confirm once more.";
      case "vault":
        return "The system vault refused the access code.";
      case "camera":
        return "The camera does not answer.";
      case "network":
        return "No answer from the Internet. Try again later.";
      case "link":
        return `No browser opened. The address is ${failure.address}`;
      case "storage":
        return "Buse cannot write to the disk.";
      case "disabled":
      case "invalid":
        return "This is not possible for now.";
    }
    return "This is not possible for now.";
  },
};
