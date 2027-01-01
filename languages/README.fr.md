# Scorpion's Rebar : Resizable BAR pour les cartes NVIDIA, AMD et Intel Arc

[English](../README.md) · [简体中文](README.zh-CN.md) · [Español](README.es.md) · [Português (Brasil)](README.pt-BR.md) · [Русский](README.ru.md) · [Türkçe](README.tr.md) · **Français** · [日本語](README.ja.md) · [Magyar](README.hu.md)

> Cette page est une version courte. La [page en anglais](../README.md) est complète et toujours à jour. Depuis la version 1.9.3, les programmes Setup (préparation de la clé USB) et Games (vos jeux) sont aussi en français : ils prennent la langue de Windows, et vous pouvez la changer dans la liste en haut à droite. Seul l'écran affiché au démarrage de la clé USB reste en anglais.

**Une phrase vous paraît bizarre ?** Cette page a été relue par un francophone, mais une erreur a pu nous échapper. [Dites-le-nous](https://github.com/Wallsy19/scorpions-rebar/issues/new?template=translation.yml) : envoyez simplement la phrase et votre correction. Pas besoin de savoir programmer.

Scorpion's Rebar active le Resizable BAR (ReBAR) sur les cartes **NVIDIA** et **AMD** quand le BIOS ne propose pas cette option, **sans rien flasher** : ni le BIOS, ni la carte graphique ne sont modifiés. Un petit programme sur une clé USB active le ReBAR, puis démarre Windows ou Linux.

- **Pour tous les jeux et programmes**, jusqu'au redémarrage. Démarrez le PC depuis la clé USB à chaque fois que vous l'allumez.
- **Facile à annuler.** Redémarrez sans la clé USB et le ReBAR est désactivé. Seuls les réglages du pilote graphique que vous avez modifiés sont conservés, jusqu'à ce que vous les annuliez.
- **Fonctionne avec ou sans Secure Boot (démarrage sécurisé).**
- **Gratuit.**

**[Télécharger la dernière version](https://github.com/Wallsy19/scorpions-rebar/releases/latest)**

> [!NOTE]
> Rien n'est flashé : votre carte mère ne peut donc pas être rendue inutilisable par un flash raté. Je l'utilise sur mon propre PC et, jusqu'ici, personne n'a signalé de dégât. Avant de commencer, enregistrez votre travail et, si vous utilisez BitLocker, préparez votre clé de récupération. Si un démarrage se passe mal, maintenez le bouton d'alimentation jusqu'à ce que le PC s'éteigne, retirez la clé USB, puis rallumez-le : il démarrera normalement. Si l'écran reste noir, sans même l'image du BIOS, débranchez le câble d'alimentation pendant 30 secondes. Lisez aussi [Avant de commencer](#avant-de-commencer).

## Est-ce que ma carte est compatible ?

| État | Carte |
|---|---|
| ✅ Compatible (testé par nous ou par des utilisateurs) | GTX 1650, GTX 1660 Super, GTX 1660 Ti, RTX 2060 6 GB, RTX 2060 12 GB, RTX 2060 Super, RTX 2070, RTX 2070 Super, RTX 2080 Super, RTX 2080 Ti, RTX 3060 12 GB, RTX 5060 Ti 16 GB, GTX 1050 Ti, GTX 1060 6 GB, GTX 1070, GTX 1080, GTX 1080 Ti, Titan Xp, AMD RX 6750 GRE 12 GB, AMD RX 7600, AMD RX 6600, AMD RX 6600M, AMD RX 5500 XT, AMD RX 580, AMD RX 560 4 GB, AMD RX 470, AMD RX Vega 56 |
| 🟡 Pas encore testé : dites-nous ce que ça donne | Les autres RTX 20 et GTX 16 ; les RTX 30, 40 et 50 et les AMD RX 400 à RX 9000, RX Vega et Radeon VII, si le BIOS de la carte mère n'a pas l'option Resizable BAR ; les autres GTX 10 et la Titan V, seulement à partir de la version 1.9.3 |
| ❌ Incompatible | GTX 900 et plus anciennes ; AMD R9, R7 et plus anciennes ; puces graphiques intégrées au processeur ; cartes mères sans UEFI |

Votre carte n'a pas encore été testée ? La première fois, appuyez sur **R** au démarrage de la clé USB : le programme crée un rapport, sans rien changer. [Envoyez-nous ce rapport](https://github.com/Wallsy19/scorpions-rebar/issues/new/choose), s'il vous plaît.

Vous avez une RTX 30 ou plus récente, ou une AMD, et votre BIOS a l'option Resizable BAR ? Activez simplement cette option : vous n'avez pas besoin de Scorpion's Rebar.

## Avant de commencer

- Dans les réglages du BIOS, **activez Above 4G Decoding**. Vous ne trouvez pas ce réglage ? Sur un PC de bureau avec Windows, il n'est plus toujours nécessaire depuis la version 1.9.3.
- Le PC doit pouvoir démarrer en mode UEFI. Pour savoir comment Windows est installé, ouvrez `msinfo32` et regardez la ligne *Mode BIOS*. Si elle indique *Hérité* (Legacy) au lieu de *UEFI*, Scorpion's Rebar fonctionne quand même sur la plupart des cartes mères : Setup ajoute lui-même les fichiers de démarrage manquants.
- **BitLocker ou chiffrement de l'appareil :** préparez votre **clé de récupération**, Windows peut vous la demander.
- ⚠️ **Tout ce que contient la clé USB que vous choisissez dans Setup sera effacé.**

## Comment l'utiliser

1. Téléchargez `Scorpions-Rebar-<version>-Setup.exe` depuis [Releases](https://github.com/Wallsy19/scorpions-rebar/releases/latest) et ouvrez-le (Windows 10 et 11). Ce programme n'a pas de certificat payant : Windows peut donc afficher l'avertissement *Windows a protégé votre ordinateur*. Dans ce cas, cliquez sur *Informations complémentaires*, puis sur *Exécuter quand même*.
2. Choisissez votre clé USB et cliquez sur **Créer**. Setup choisit la bonne version, avec ou sans Secure Boot, et vous indique la suite. Avec une RX 400, RX 500, RX Vega ou Radeon VII, il vous propose aussi d'activer le réglage dont le pilote AMD a besoin : cliquez sur *Oui*.
3. Redémarrez, ouvrez le menu de démarrage (F12 chez Gigabyte, F8 chez ASUS, F11 chez MSI et ASRock) et choisissez la ligne `UEFI:` de la clé USB.
4. Appuyez sur une touche :

   | Touche | Ce qu'elle fait |
   |---|---|
   | **Entrée (Enter)**, ou attendez 10 secondes | Démarre Windows ou Linux avec le ReBAR (*the big window* à l'écran) |
   | **N** | Démarre Windows ou Linux normalement, sans le ReBAR |
   | **R** | Crée un rapport, sans rien changer |

5. L'écran peut rester noir une ou deux minutes. Si rien ne s'affiche après 5 minutes, maintenez le bouton d'alimentation jusqu'à ce que le PC s'éteigne, retirez la clé USB, puis rallumez-le : il démarrera normalement.
6. Une fois Windows démarré, ouvrez votre clé USB, puis double-cliquez sur `Scorpions-Rebar-Games.exe`. Avec une carte NVIDIA, cliquez sur **Activer dans tous mes jeux** : sinon, le pilote NVIDIA n'utilise pas le ReBAR dans la plupart des jeux. Avec une carte AMD, le programme vous indique si le pilote AMD utilise le ReBAR.

**Comment savoir si le ReBAR est activé ?** Ouvrez le logiciel *GPU-Z*, page *Advanced* (avancé), puis *Resizable BAR*, et regardez la taille affichée. Sans Scorpion's Rebar, elle est de 256 MB. Si elle est plus grande, le ReBAR est activé. Seule cette taille compte : avec les GTX 16 et RTX 20, l'application NVIDIA indique toujours « non », c'est normal.

## Avec Secure Boot activé

Au premier démarrage seulement, un écran bleu en anglais s'affiche. Ce n'est pas un plantage : Secure Boot vous demande d'autoriser Scorpion's Rebar.

1. *Security Violation* (alerte de sécurité) : appuyez sur Entrée (Enter).
2. *Press any key to perform MOK management* (appuyez sur une touche pour gérer les clés) : appuyez sur n'importe quelle touche, vous avez 10 secondes.
3. Choisissez **Enroll key from disk** (ajouter une clé depuis un disque), puis la clé USB, puis `scorpions-rebar.cer`.
4. Choisissez **View key 0** (voir la clé). La suite de lettres et de chiffres sous *[Fingerprint]* (empreinte) doit être :

   ```
   d6 a7 e5 2c 84 6c a2 80 67 7f
   ed 4c 03 9e 1a f9 ba b5 de 8d
   ```

   Elle est différente ? N'allez pas plus loin : choisissez **Continue** (continuer), puis **No** (non). Elle est identique ? Appuyez sur Entrée (Enter), puis choisissez **Continue** (continuer) et **Yes** (oui).
5. Choisissez **Reboot** (redémarrer), puis démarrez à nouveau depuis la clé USB.

## À quoi s'attendre

Ne vous attendez pas à un miracle : certains jeux gagnent en performances, d'autres en perdent, et d'autres ne changent pas. Dans le programme Games, le bouton **Trouver le meilleur réglage** teste un jeu avec plusieurs réglages et vous indique le meilleur.

Le programme de la clé USB ne lit et ne modifie ni les fichiers ni la mémoire de vos jeux, et il n'installe aucun pilote.

## Si ça ne fonctionne pas

Redémarrez sans la clé USB. Ensuite, [envoyez-nous un rapport](https://github.com/Wallsy19/scorpions-rebar/issues/new/choose) avec le fichier `scorpions-rebar.txt` de la clé USB. Vous pouvez écrire en français. Si tout fonctionne, dites-le-nous aussi !

Plus de détails sur la page en anglais : [cartes AMD](../README.md#amd-cards), [Secure Boot](../README.md#with-secure-boot-on), [problèmes et solutions](../README.md#if-it-does-not-work).

## Licence

Le code est ouvert, sous la [GNU GPL, version 3](../LICENSE.md) : vous pouvez l'utiliser gratuitement, le partager, le modifier et publier votre propre version, toujours sous la même licence et avec le code source. Le [crédit](../CREDIT.md) doit rester dans chaque copie et dans chaque version modifiée, et une version modifiée doit dire qu'elle l'est. Ce sont les textes en anglais qui font foi. Le crédit est cette ligne :

```
Scorpion's Rebar by Wallsy: https://github.com/Wallsy19/scorpions-rebar
```

Les seuls téléchargements officiels sont sur la page [Releases](https://github.com/Wallsy19/scorpions-rebar/releases) de ce projet. NVIDIA et AMD n'ont ni créé, ni soutenu, ni approuvé ce projet.
