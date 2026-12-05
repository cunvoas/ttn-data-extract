# Documentation fonctionnelle — Interface Qualité de l'air (`frontend-vue`)

Application web statique permettant de visualiser l'évolution des concentrations de particules fines (**PM2.5** et **PM10**) d'une station de mesure, de les comparer aux seuils recommandés par l'**OMS (2021)** et d'analyser les dépassements sur n'importe quelle période.

---

## 1. Parcours utilisateur & organisation de l'écran

L'interface s'organise en trois zones verticales :

1. **Barre d'en-tête et de contrôle (`App.vue`)**
   - Affiche le nom de la station (`stationName`) et la mention d'attribution (`sourceAttribution`).
   - **Onglets polluants** : bascule instantanée entre `PM2.5` et `PM10` (sans recharger les données réseau).
   - **Bascule de source** *(visible uniquement si `apiBaseUrl` est configuré)* : permet de passer entre **JSON statique** (fichiers précalculés) et **API live** (requêtes temps réel sur le backend Rust).
   - **Sélecteur de période** : 4 niveaux de granularité temporelle (`Semaine (30 min)`, `Mois (1 h)`, `Trimestre (6 h)`, `Année (Jour)`), complété à droite par :
     - une **liste déroulante de période précise** en mode `JSON statique` (ex. *Semaine 49 (2026)*, *Décembre 2026*, *T4 2026 (Oct–Déc)*, *Année 2026*) ;
     - un **sélecteur de plage libre** (`Date début → Date fin` + pas d'agrégation + bouton *Charger*) en mode `API live`.

2. **Graphique principal (`AirQualityChart.vue`)**
   - Rendu **Canvas** (Apache ECharts) avec sous-échantillonnage adaptatif **`lttb`** pour rester fluide même sur plusieurs milliers de points.
   - Courbe principale en bleu marine (`#1e3a8a`) sur grille discrète en pointillés.
   - **Lignes de seuils OMS (`markLine`)** tracées directement sur le graphique (ex. seuil 24 h en rouge `#ef4444` tireté, seuil annuel en ambre `#f59e0b` pointillé) avec étiquette de valeur.
   - **Infobulle détaillée** au survol : date/heure locale (`fr-FR`) et concentration exacte en `µg/m³`.
   - **Zoom interactif (`dataZoom`)** : molette/pincement dans le graphique ou curseur horizontal sous l'axe des dates.
   - **Export PNG** : icône en haut à droite générant une image haute définition (`pixelRatio: 2`) nommée d'après la station et le polluant.

3. **Repères OMS & synthèse dynamique (`ThresholdSummary.vue`)**
   - **Encart pédagogique** (à gauche) : liste les seuils OMS configurés pour le polluant actif avec pastille couleur et explication.
   - **Tableau récapitulatif** (à droite) : recalculé **en temps réel** sur la fenêtre visible (se met à jour dès que l'utilisateur zoome avec `dataZoom`) :
     - Nombre de mesures valides analysées
     - Moyenne sur la période affichée (`µg/m³`)
     - Pic maximal atteint avec date et heure précises
     - Nombre et pourcentage de dépassements pour chaque seuil OMS

---

## 2. Fonctionnement des deux modes de source de données

```mermaid
flowchart TD
    START([Ouverture de l'application]) --> CFG[Chargement ./config.json]
    CFG --> MODE{dataSource.mode}

    MODE -->|static| IDX[Chargement data/index.json]
    IDX --> LIST[Alimente la liste des périodes<br/>week / month / quarter / year]
    LIST --> ONE[Chargement d'UN seul fichier JSON<br/>ex: data/month/2026-12.json]
    ONE --> CACHE[(Cache mémoire Map)]

    MODE -->|api| QUERY[Requête GET /api/devices/id/series<br/>from, to, bucket]
    QUERY --> CACHE

    CACHE --> CHART[Graphique ECharts + dataZoom]
    CHART -->|Fenêtre visible| STATS[Synthèse OMS dynamique]
```

### Mode `static` (par défaut — GitHub Pages)
- Au démarrage, charge uniquement `data/index.json` qui recense les partitions disponibles, triées de la plus récente à la plus ancienne.
- Lorsqu'un utilisateur choisit un type de période (`Semaine`, `Mois`, `Trimestre`, `Année`), la période la plus récente est sélectionnée automatiquement.
- **Un seul fichier JSON est téléchargé à la fois** ; les fichiers déjà consultés sont mis en cache en mémoire (`Map`) pour une navigation instantanée sans nouvel appel réseau.

### Mode `api` (connexion directe au backend `actix-web`)
- Interroge `GET {apiBaseUrl}/api/devices/{deviceId}/series?from=...&to=...&bucket=...`.
- Cliquer sur un onglet de période (`Semaine`, `Mois`, `Trimestre`, `Année`) pré-remplit automatiquement la plage de dates correspondante et le pas d'agrégation (`30m`, `1h`, `6h`, `1d`).
- L'utilisateur peut également saisir une **plage libre** de date à date et choisir librement le pas d'agrégation avant de cliquer sur **Charger**.

---

## 3. Configuration sans recompilation (`public/config.json`)

Tout le paramétrage métier réside dans `frontend-vue/public/config.json`, chargé dynamiquement au démarrage :

| Champ | Rôle fonctionnel |
|---|---|
| `stationName` | Titre principal de la page et préfixe des exports PNG |
| `sourceAttribution` | Sous-titre d'attribution affiché dans l'en-tête |
| `dataSource.mode` | Mode actif au chargement : `"static"` ou `"api"` |
| `dataSource.staticBaseUrl` | Préfixe URL des fichiers statiques (vide `""` pour chemins relatifs `./data/...`) |
| `dataSource.apiBaseUrl` | URL du backend Rust ; s'il est vide, le bouton de bascule `API live` est masqué |
| `dataSource.deviceId` | Identifiant du capteur interrogé en mode `"api"` |
| `pollutants.<clé>` | Définit chaque onglet polluant (`label`, `unit`, `color`, liste `thresholds`) |
| `thresholds[]` | Chaque seuil OMS (`label`, `value`, `color`, `lineStyle`, `description`) pilote à la fois les `markLine` du graphique, l'encart pédagogique et le calcul des dépassements |

---

## 4. États de l'interface

- **Chargement initial** : affiche un encart d'attente jusqu'au chargement de `config.json` et de la première série.
- **Erreur réseau / HTTP** : affiche un bandeau rouge explicite (ex. `config.json` introuvable, API inaccessible ou HTTP 400/500) sans faire planter l'application.
- **Aucune mesure sur la période** : le graphique reste vide et le tableau de synthèse affiche *« Aucune mesure disponible sur cette fenêtre temporelle »*.
