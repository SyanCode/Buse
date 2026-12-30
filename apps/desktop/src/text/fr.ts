import type { Change, Check, Failure, Material, Print, PrinterState, Quality, SliceError } from "../bridge";

const material: Record<Material, string> = {
  pla: "PLA",
  plaMatte: "PLA mat",
  plaSilk: "PLA satiné",
  petg: "PETG",
  petgHf: "PETG HF",
  tpu: "TPU",
};

export const fr = {
  material,
  moments: { prepare: "Préparer", print: "Imprimer", follow: "Suivre" },
  history: "Historique",
  guides: "Guides",
  preferences: "Réglages",
  close: "Fermer",
  cancel: "Annuler",
  back: "Retour",
  next: "Suivant",
  save: "Enregistrer",
  remove: "Supprimer",
  details: "Voir le détail",
  yes: "Oui",
  no: "Non",
  simulated: "Imprimante simulée",

  printer: {
    none: "Aucune imprimante",
    link: {
      connecting: "Connexion en cours",
      online: "Connectée",
      lost: "Connexion perdue",
      codeRefused: "Code d'accès refusé",
      wrongPrinter: "Autre appareil à cette adresse",
    },
    phase: (state: PrinterState): string => {
      switch (state.phase.kind) {
        case "idle":
          return "Prête";
        case "preparing":
          return "Se prépare";
        case "printing":
          return "Imprime";
        case "paused":
          return "En pause";
        case "finished":
          return "Impression finie";
        case "failed":
          return "Impression arrêtée";
        case "other":
          return `État inconnu (${state.phase.raw})`;
      }
    },
    nozzle: "Buse",
    bed: "Plateau",
    target: (value: string) => `vers ${value}`,
    layer: "Couche",
    light: "Éclairage",
    lightOn: "Allumer la lumière",
    lightOff: "Éteindre la lumière",
    error: (code: string) => `L'imprimante signale l'erreur ${code}. Son écran affiche le message.`,
    lost: "Connexion perdue. Buse réessaie tout seul.",
    neverHeard: "L'imprimante ne répond pas. Vérifie qu'elle est allumée et sur le même réseau.",
    lastKnown: (age: string) => `Dernières valeurs reçues ${age}.`,
    ago: (seconds: number) => {
      if (seconds < 60) return `il y a ${Math.max(1, Math.round(seconds))} s`;
      if (seconds < 5400) return `il y a ${Math.round(seconds / 60)} min`;
      return `il y a ${Math.round(seconds / 3600)} h`;
    },
    codeRefused:
      "L'imprimante refuse ce code. Il change parfois tout seul : relis-le sur son écran, puis saisis-le ici.",
    wrongPrinter:
      "L'appareil à cette adresse n'est pas ton imprimante. Buse ne lui a pas envoyé le code.",
    enterCode: "Saisir le code",
    connectAgain: "Se connecter",
  },

  connect: {
    title: "Ton imprimante",
    intro:
      "Buse cherche les A1 mini allumées sur ton réseau. Le code d'accès se trouve dans les réglages réseau de l'imprimante.",
    searching: "Recherche en cours, environ dix secondes",
    search: "Chercher encore",
    found: "Imprimantes trouvées",
    nothing: "Aucune imprimante trouvée. Tu peux saisir son adresse et son numéro de série.",
    notA1Mini: "Ce n'est pas une A1 mini",
    manual: "Saisir l'adresse à la main",
    host: "Adresse IP",
    serial: "Numéro de série",
    code: "Code d'accès",
    codeHint: "Huit caractères. Il reste dans le coffre de ton système, jamais dans un fichier.",
    invalid: "L'adresse, le numéro de série ou le code n'a pas la bonne forme.",
    connect: "Se connecter",
    demo: "Essayer avec une imprimante simulée",
    demoHint: "Rien n'est imprimé. Tout le reste marche comme en vrai.",
    leaveDemo: "Quitter la simulation",
    forget: "Oublier cette imprimante",
    access: "Ce que Buse peut faire",
    accessRead: "Avec le code seul : voir l'état et la caméra.",
    accessFull:
      "Pour lancer, mettre en pause ou arrêter : active sur l'écran de l'imprimante le mode réseau local, puis le mode développeur.",
    accessWarning:
      "Avant de l'activer : l'imprimante quitte le cloud, Bambu Handy ne la voit plus, et le code d'accès peut changer.",
    mode: {
      looksOn: "Le mode développeur semble actif.",
      looksOff: "Le mode développeur semble inactif.",
      unknown: "L'imprimante ne dit pas si le mode développeur est actif.",
    },
  },

  engine: {
    title: "Moteur de découpe",
    intro:
      "Buse utilise OrcaSlicer, un logiciel libre, pour transformer un modèle en couches. Il reste un programme séparé.",
    ready: (version: string) => `OrcaSlicer ${version} est prêt.`,
    other: "Buse utilise ton installation d'OrcaSlicer. Elle n'a peut-être pas été essayée avec Buse.",
    missing: "OrcaSlicer n'est pas encore installé.",
    install: (megabytes: number | null) =>
      megabytes ? `Télécharger OrcaSlicer, ${megabytes} Mo` : "Télécharger OrcaSlicer",
    origin:
      "Le fichier vient de la page officielle d'OrcaSlicer. Buse vérifie son empreinte avant de l'ouvrir.",
    received: (received: number, total: number) => `${received} Mo sur ${total} Mo`,
    unpacking: "Vérification et installation",
    choose: "Utiliser une installation existante",
    useOurs: "Revenir à la version de Buse",
    code: "Voir le code d'OrcaSlicer",
    error: {
      notAvailable:
        "Buse ne sait pas installer OrcaSlicer sur ce système. Installe-le, puis indique où il est.",
      download: "Le téléchargement a échoué. Vérifie ta connexion, puis réessaie.",
      altered: "Le fichier reçu n'est pas celui attendu. Buse l'a supprimé.",
      unpack: "Le fichier est bon, mais l'installation a échoué.",
    },
  },

  spools: {
    title: "Bobine",
    all: "Tes bobines",
    mounted: "Montée",
    mount: "Monter",
    choose: "Choisir une bobine",
    change: "Changer",
    none: "Aucune bobine montée",
    empty: "Ajoute la bobine posée sur ton imprimante. Buse règle les températures pour elle.",
    add: "Ajouter une bobine",
    edit: "Modifier",
    addTitle: "Nouvelle bobine",
    editTitle: "Modifier la bobine",
    material: "Matière",
    brand: "Marque",
    colorName: "Nom de la couleur",
    color: "Couleur",
    transparent: "Filament transparent",
    remaining: "Poids restant, en grammes",
    left: (weight: string) => `reste ${weight}`,
    nozzle: "Température de la buse",
    nozzleDefault: (value: number) => `Automatique, ${value} °C`,
    nozzleRange: (min: number, max: number) => `Entre ${min} et ${max} °C pour cette matière.`,
    presets: [
      ["Orange", "F07522"],
      ["Rouge", "C8262C"],
      ["Jaune", "F2C230"],
      ["Vert", "2F8A4C"],
      ["Bleu", "1C55D6"],
      ["Noir", "161616"],
      ["Gris", "8A8D8F"],
      ["Blanc", "FFFFFF"],
    ] as [string, string][],
    confirmRemove: (name: string) => `Supprimer la bobine ${name} ?`,
  },

  plate: {
    drop: "Dépose un fichier STL, 3MF ou OBJ",
    dropHere: "Dépose le fichier ici",
    open: "Ouvrir un fichier",
    add: "Ajouter une pièce",
    clear: "Vider le plateau",
    restore: "Remettre les pièces d'avant",
    parts: "Pièces",
    label: "Plateau en 3D. Les flèches déplacent la pièce choisie, R la fait tourner.",
    turn: "Tourner",
    turnLabel: (axis: string) => `Tourner de 45° autour de ${axis}`,
    lay: "Poser sur une face",
    layHint: "Clique sur la face à poser sur le plateau.",
    duplicate: "Dupliquer",
    scale: "Taille",
    tooBig: (name: string) => `${name} dépasse du plateau.`,
    noGraphics: "La vue 3D ne démarre pas sur cet ordinateur. Le reste fonctionne.",
    tooManyPlates: (count: number) => `Ce fichier contient ${count} plateaux.`,
    plateNumber: (index: number) => `Plateau ${index}`,
    fromFile: (material: string, mounted: string | null) =>
      mounted
        ? `Le fichier a été préparé pour du ${material}. Buse garde ta bobine : ${mounted}.`
        : `Le fichier a été préparé pour du ${material}.`,
    ignoredCode: "Ce fichier contient des commandes ajoutées par son auteur. Buse ne les utilise pas.",
    showCode: "Lire ces commandes",
    ignoredParts: (count: number) =>
      count === 1
        ? "Une découpe ou un modificateur du fichier est ignoré."
        : `${count} découpes ou modificateurs du fichier sont ignorés.`,
    from: (site: string) => `Téléchargé depuis ${site}`,
    licence: "Buse n'a pas lu l'auteur ni la licence. Regarde la page du modèle avant de le partager.",
  },

  quality: {
    title: "Qualité",
    names: { fast: "Rapide", normal: "Normal", strong: "Solide" } as Record<Quality, string>,
    about: {
      fast: "Couches de 0,24 mm. Moins fin, plus vite.",
      normal: "Couches de 0,20 mm, 2 parois, 15 % de remplissage.",
      strong: "4 parois, 30 % de remplissage.",
    } as Record<Quality, string>,
  },
  hold: {
    title: "Tenue sur le plateau",
    auto: "Auto",
    autoAbout: "Ajoute une bordure seulement si la pièce en a besoin.",
    brim: "Bordure",
    brimAbout: "Quelques lignes autour de la pièce, à retirer après.",
  },
  settings: {
    open: "Tous les réglages",
    title: "Tous les réglages",
    search: "Chercher un réglage",
    changed: "Changés",
    common: "Courants",
    others: "Autres réglages d'OrcaSlicer",
    nothing: "Aucun réglage ne correspond.",
    fromFile: "vient du fichier",
    byHand: "changé par toi",
    undo: "Rétablir",
    usually: (value: string) => `d'habitude ${value}`,
    count: (count: number) => (count === 1 ? "1 réglage changé" : `${count} réglages changés`),
    invalid: "Cette valeur n'est pas acceptée.",
    names: {
      layer_height: "Hauteur de couche, en mm",
      initial_layer_print_height: "Hauteur de la première couche, en mm",
      wall_loops: "Nombre de parois",
      top_shell_layers: "Couches pleines du dessus",
      bottom_shell_layers: "Couches pleines du dessous",
      sparse_infill_density: "Remplissage",
      sparse_infill_pattern: "Motif de remplissage",
      seam_position: "Position de la couture",
      enable_support: "Supports",
      support_type: "Type de supports",
      support_threshold_angle: "Angle qui demande un support, en degrés",
      support_on_build_plate_only: "Supports posés sur le plateau seulement",
      support_top_z_distance: "Écart entre support et pièce, en mm",
      brim_type: "Bordure",
      brim_width: "Largeur de la bordure, en mm",
      elefant_foot_compensation: "Correction du pied évasé, en mm",
      xy_hole_compensation: "Correction des trous, en mm",
      xy_contour_compensation: "Correction du contour, en mm",
      ironing_type: "Lissage du dessus",
      wall_generator: "Calcul des parois",
      spiral_mode: "Mode vase",
      outer_wall_speed: "Vitesse de la paroi visible, en mm/s",
      inner_wall_speed: "Vitesse des parois intérieures, en mm/s",
      sparse_infill_speed: "Vitesse du remplissage, en mm/s",
      initial_layer_speed: "Vitesse de la première couche, en mm/s",
    } as Record<string, string>,
    values: {
      grid: "Grille",
      gyroid: "Gyroïde",
      cubic: "Cubique",
      adaptivecubic: "Cubique adaptatif",
      honeycomb: "Nid d'abeille",
      triangles: "Triangles",
      line: "Lignes",
      lightning: "Éclair",
      aligned: "Alignée",
      nearest: "Au plus près",
      back: "À l'arrière",
      random: "Au hasard",
      "tree(auto)": "En arbre",
      "normal(auto)": "Droits",
      auto_brim: "Auto",
      outer_only: "Autour de la pièce",
      no_brim: "Aucune",
      "no ironing": "Aucun",
      top: "Toutes les faces du dessus",
      topmost: "La dernière face seulement",
      solid: "Toutes les couches pleines",
      classic: "Classique",
      arachne: "Largeur variable",
    } as Record<string, string>,
  },

  slice: {
    start: "Découper",
    running: (seconds: number) => `Découpe en cours, ${seconds} s`,
    time: "Durée",
    weight: "Filament",
    height: "Hauteur",
    temperatures: "Températures",
    temperaturesValue: (nozzle: string, bed: string) => `buse ${nozzle}, plateau ${bed}`,
    estimate: "Durée calculée par OrcaSlicer. L'imprimante ajoute sa mise en chauffe.",
    failed: "La découpe a échoué.",
    log: "Journal d'OrcaSlicer",
    noLog: "OrcaSlicer n'a rien écrit.",
    error: (error: SliceError): string => {
      switch (error.kind) {
        case "setting":
          return `OrcaSlicer n'accepte pas la valeur du réglage « ${error.key} ».`;
        case "engine":
          return "OrcaSlicer ne démarre pas. Réinstalle-le depuis les réglages.";
        case "tooBig":
          return "La pièce dépasse du plateau ou de la hauteur permise.";
        case "unreadable":
          return "OrcaSlicer ne comprend pas ce modèle. Il est peut-être abîmé.";
        case "timedOut":
          return "La découpe a pris trop de temps. Buse l'a arrêtée.";
        case "failed":
          return "OrcaSlicer s'est arrêté avec une erreur.";
      }
    },
    overhangs: "Une partie de la pièce s'imprimerait dans le vide.",
    addSupports: "Ajouter des supports",
    check: "Vérifier avant d'imprimer",
  },

  check: {
    title: "Avant d'imprimer",
    nothing: "Rien à imprimer pour l'instant. Prépare une pièce et découpe-la.",
    goPrepare: "Aller à Préparer",
    line: (check: Check): string => {
      switch (check.id) {
        case "printer":
          if (!check.online) return "L'imprimante n'est pas connectée.";
          return check.free ? "L'imprimante est prête." : "L'imprimante est déjà occupée.";
        case "access":
          return check.known
            ? "Le mode développeur semble inactif : l'imprimante risque de refuser."
            : "Buse ne sait pas si l'imprimante acceptera la commande.";
        case "filament":
          if (!check.spool) return "Aucune bobine n'est montée.";
          return check.level === "ok"
            ? `Découpé pour du ${check.file}, à ${check.nozzle} °C.`
            : `Le fichier est réglé pour du ${check.file} à ${check.nozzle} °C, ta bobine est du ${check.spool} (${check.nozzleMin} à ${check.nozzleMax} °C).`;
        case "declared":
          if (check.level === "ok") return "L'imprimante connaît cette bobine.";
          return check.material
            ? `L'imprimante a une autre bobine en mémoire : ${check.material}, de cette couleur.`
            : "L'imprimante ne sait pas quelle bobine est montée.";
        case "machine":
          if (check.level === "ok") return "Fichier prévu pour une A1 mini, buse de 0,4 mm.";
          return check.nozzle
            ? `Le fichier ne correspond pas à cette machine (buse de ${check.nozzle} mm).`
            : "L'imprimante n'a pas dit quelle buse elle porte.";
        case "volume":
          return check.level === "ok" ? "La pièce tient sur le plateau." : "La pièce dépasse du plateau.";
        case "quantity":
          return check.level === "ok"
            ? "Il reste assez de filament."
            : `Il manque peut-être du filament : ${Math.ceil(check.needed)} g nécessaires, ${Math.floor(check.left)} g restants.`;
        case "overhangs":
          return "Une partie de la pièce s'imprimerait dans le vide.";
        case "rightSpool":
          return "C'est bien cette bobine sur l'imprimante ?";
        case "flowing":
          return "Du plastique est sorti de la buse après le chargement ?";
        case "emptyPlate":
          return "Le plateau est vide et rien ne gêne le mouvement ?";
      }
    },
    help: {
      rightSpool: (spool: string) => `Regarde : ${spool}. L'imprimante ne peut pas le voir.`,
      flowing: "Charge le filament et regarde sous la buse.",
      emptyPlate:
        "Retire la pièce d'avant, les outils et les objets autour. Plaque texturée en place.",
    },
    declare: "Corriger sur l'imprimante",
    howToEnable: "Comment l'activer",
    howToLoad: "Charger un fil",
    noSupports: "Continuer sans supports, ou les ajouter dans Préparer.",
    print: (time: string) => `Imprimer, ${time}`,
    printSimulated: (time: string) => `Simuler l'impression, ${time}`,
    remaining: (count: number) =>
      count === 1 ? "Réponds à la dernière question." : `Réponds aux ${count} questions.`,
    blocked: "Corrige ce qui est barré pour continuer.",
    unattended: "Reste à côté : une impression ne se laisse pas sans surveillance.",
    levels: { ok: "Bon", warn: "À savoir", ask: "À confirmer", block: "Bloque" },
  },

  launch: {
    sending: (percent: number) => `Envoi du fichier, ${percent} %`,
    starting: "Démarrage demandé",
    notSent: "Le fichier n'est pas arrivé jusqu'à l'imprimante. Rien n'a démarré.",
    changed: "Quelque chose a changé pendant l'envoi. Rien n'a démarré : vérifie la liste.",
    refused: (code: string | null) =>
      code === "0502-4007"
        ? "L'imprimante refuse les commandes : son mode développeur est inactif. Rien n'a démarré."
        : code
          ? `L'imprimante a refusé de démarrer, avec le code ${code}.`
          : "L'imprimante a refusé de démarrer.",
    unconfirmed:
      "L'imprimante n'a pas répondu. Buse ne renvoie pas la commande : regarde si elle a démarré.",
    understood: "Compris",
  },

  follow: {
    nothing: "Rien ne s'imprime.",
    nothingAbout: "Une impression lancée depuis Buse ou ailleurs s'affichera ici.",
    remaining: "Temps restant",
    unknownTime: "Pas encore connu",
    endsAt: (time: string) => `Fin vers ${time}`,
    layerOf: (layer: number, total: number) => `${layer} sur ${total}`,
    printed: (done: string, total: string) => `${done} imprimés sur ${total}`,
    ruler: "Hauteur imprimée",
    pause: "Pause",
    resume: "Reprendre",
    stop: "Arrêter",
    stopTitle: "Arrêter l'impression ?",
    stopAbout: "La pièce restera inachevée. Une impression arrêtée ne reprend pas.",
    stopConfirm: "Arrêter l'impression",
    stopKeep: "Continuer à imprimer",
    asked: "Claude demande d'arrêter.",
    sticks: "Ça colle ?",
    sticksAbout: "Les deux premières couches sont faites. Regarde l'image : l'impression continue.",
    sticksYes: "Continuer",
    stopAsked: "Arrêt demandé",
    elsewhere: "Cette impression n'a pas été lancée depuis Buse.",
    ended: {
      running: "Impression en cours",
      finished: "C'est fini",
      failed: "L'impression a échoué",
      stopped: "Impression arrêtée",
      unknown: "Impression terminée sans Buse",
    } as Record<Print["status"], string>,
    endedAbout: {
      running: "",
      finished: "Laisse le plateau refroidir, puis retire la pièce.",
      failed: "L'écran de l'imprimante dit pourquoi. Le guide « Rien ne sort » peut aider.",
      stopped: "Laisse refroidir, puis retire ce qui reste sur le plateau.",
      unknown: "Buse n'était pas connecté à la fin. Regarde la pièce pour savoir si elle est finie.",
    } as Record<Print["status"], string>,
    verdict: "Le résultat",
    good: "Réussie",
    bad: "Ratée",
    why: "Pourquoi ?",
    done: "Ranger dans l'historique",
  },

  camera: {
    label: "Image de la caméra de l'imprimante",
    waiting: "La caméra démarre",
    none: "Pas d'image. L'imprimante n'est pas connectée.",
    error: "La caméra ne répond pas. Buse réessaie.",
    age: (age: string) => `Image reçue ${age}`,
  },

  past: {
    empty: "Aucune impression pour l'instant. La première apparaîtra ici.",
    again: "Refaire",
    againAbout: "Remet les pièces et les réglages. Toutes les vérifications recommencent.",
    forget: "Effacer de l'historique",
    noPhoto: "Pas de photo",
    stoppedAt: (layer: number, total: number) => `Couche ${layer} sur ${total}`,
    status: {
      running: "En cours",
      finished: "Finie",
      failed: "Échouée",
      stopped: "Arrêtée",
      unknown: "Fin non vue",
    } as Record<Print["status"], string>,
    change: (change: Change) => `${change.key} : ${change.value}`,
  },

  prefs: {
    language: "Langue",
    system: "Celle du système",
    theme: "Thème",
    themeSystem: "Celui du système",
    light: "Clair",
    dark: "Sombre",
    printer: "Imprimante",
    engine: "Moteur de découpe",
    browser: "Navigateur",
    browserAbout:
      "L'extension ajoute « Ouvrir dans Buse » au clic droit sur un lien vers un modèle. Buse doit d'abord autoriser ton navigateur.",
    browserOn: "Autoriser le navigateur",
    browserOff: "Ne plus autoriser",
    browserLinked: "Chrome, Edge et Firefox sont autorisés sur cet ordinateur.",
    extensionSteps:
      "Dans Chrome ou Edge, ouvre la page des extensions, active son mode développeur, puis choisis « Charger l'extension non empaquetée » et ce dossier :",
    browserFailed: "Le programme qui relie le navigateur est introuvable. Réinstalle Buse.",
    assistant: "Claude",
    assistantAbout:
      "Claude peut lire l'état et préparer une pièce. Il ne peut jamais lancer une impression : c'est toi qui cliques.",
    assistantConfig: "À ajouter dans la configuration de Claude :",
    assistantMissing: "Le programme qui relie Claude est introuvable. Réinstalle Buse.",
    copy: "Copier",
    copied: "Copié",
    actions: "Autoriser les actions",
    actionsAbout:
      "Pause, reprise et lumière partent sans te demander. Imprimer et arrêter ouvrent seulement l'écran de confirmation.",
    journal: "Journal des appels",
    journalAbout: "Chaque appel venu de Claude ou du navigateur est noté ici.",
    journalEmpty: "Aucun appel pour l'instant.",
    about: "À propos",
    version: (version: string) => `Buse ${version}`,
    checkUpdate: "Chercher une nouvelle version",
    upToDate: "Tu as la dernière version publiée.",
    newVersion: (version: string) => `La version ${version} est sortie.`,
    openRelease: "Ouvrir la page de téléchargement",
    independent:
      "Buse est un projet libre et indépendant, sans lien avec Bambu Lab. Le nom de l'imprimante sert seulement à dire avec quoi il marche.",
    source: "Voir le code de Buse",
    unattended: "Une impression ne se laisse pas sans surveillance.",
  },

  welcome: {
    title: "Bienvenue dans Buse",
    safety:
      "Une imprimante 3D chauffe à plus de 200 °C et bouge toute seule. Reste à portée pendant une impression.",
    safetyMore: "Garde le plateau et la zone autour libres. Buse te le redemandera à chaque fois.",
    understood: "J'ai compris",
    later: "Plus tard",
    finish: "Commencer",
    step: (step: number, total: number) => `Étape ${step} sur ${total}`,
  },

  guide: {
    title: "Guides",
    step: (step: number, total: number) => `${step} sur ${total}`,
    done: "Terminé",
    state: "Imprimante",
    list: {
      load: {
        title: "Charger un fil",
        steps: [
          "Coupe le bout du fil en biais.",
          "Pose la bobine sur son support, le fil libre de se dérouler.",
          "Pousse le fil dans le tube jusqu'à la tête d'impression.",
          "Sur l'écran de l'imprimante, lance le chargement du filament.",
          "Regarde sous la buse : du plastique doit couler.",
        ],
        question: "Du plastique est-il sorti de la buse ?",
      },
      clean: {
        title: "Nettoyer la plaque",
        steps: [
          "Attends que le plateau soit froid.",
          "Retire la plaque et plie-la un peu pour décoller les restes.",
          "Lave-la à l'eau tiède avec du liquide vaisselle.",
          "Sèche-la sans toucher la surface avec les doigts.",
          "Repose-la bien alignée sur le plateau.",
        ],
      },
      stuck: {
        title: "Rien ne sort",
        steps: [
          "Mets l'impression en pause.",
          "Vérifie que la bobine tourne et que le fil ne fait pas de nœud.",
          "Vérifie que le fil arrive bien jusqu'à la tête.",
          "Décharge le fil, coupe le bout abîmé, puis charge-le de nouveau.",
          "Si rien ne coule encore, la buse est sans doute bouchée : suis l'entretien indiqué par le fabricant.",
        ],
        question: "Du plastique est-il sorti de la buse ?",
      },
    },
  },

  failure: (failure: Failure): string => {
    switch (failure.kind) {
      case "import":
        switch (failure.reason.kind) {
          case "notFound":
            return "Ce fichier est introuvable.";
          case "format":
            return ["step", "stp"].includes(failure.reason.extension)
              ? "Buse n'ouvre pas encore les fichiers STEP. Exporte la pièce en STL ou en 3MF."
              : "Buse ouvre les fichiers STL, 3MF et OBJ.";
          case "alreadySliced":
            return "Ce fichier est déjà découpé. Buse a besoin du modèle 3D.";
          case "tooBig":
            return "Ce fichier est trop lourd pour Buse.";
          case "unreadable":
            return "Ce fichier est abîmé ou n'est pas un modèle 3D.";
          case "empty":
            return "Ce fichier ne contient aucune pièce.";
        }
        break;
      case "refused":
        return failure.code === "0502-4007"
          ? "L'imprimante refuse les commandes : son mode développeur est inactif."
          : failure.code
            ? `L'imprimante a refusé, avec le code ${failure.code}.`
            : "L'imprimante a refusé la commande.";
      case "notConnected":
        return "L'imprimante n'est pas connectée.";
      case "unconfirmed":
        return "L'imprimante n'a pas répondu. Regarde si la commande a été suivie.";
      case "blocked":
        return "Une vérification bloque l'impression.";
      case "notAnswered":
        return "Il reste une question sans réponse.";
      case "expired":
        return "Quelque chose a changé. Relis la liste, puis confirme de nouveau.";
      case "vault":
        return "Le coffre du système a refusé le code d'accès.";
      case "camera":
        return "La caméra ne répond pas.";
      case "network":
        return "Pas de réponse d'Internet. Réessaie plus tard.";
      case "link":
        return `Aucun navigateur ne s'est ouvert. L'adresse est ${failure.address}`;
      case "storage":
        return "Buse n'arrive pas à écrire sur le disque.";
      case "disabled":
      case "invalid":
        return "Ce n'est pas possible pour l'instant.";
    }
    return "Ce n'est pas possible pour l'instant.";
  },
};

export type Text = typeof fr;
