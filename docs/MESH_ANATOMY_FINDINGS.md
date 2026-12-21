# Mesh anatomy findings

## Changes made in this session

- Both body generators had the torso width and depth radii assigned to the wrong axes. A `+Y` loft puts its first radius along Z and its second radius along X. Swapping those values widened the torso across the shoulders and reduced its front-to-back depth. The change is in `tools/generators/gen_canonical_v1.py` and `tools/generators/gen_highpoly_v1.py`.
- Highpoly eye meshes gained pupil and highlight layers at LOD0. The highpoly eye and mouth surfaces also gained curved contours.
- Highpoly mouths now use two full-width lip forms instead of separate lip-corner pieces. Smile, sad, and smirk morphs curve the ends of the lips and cavity together. This addresses the detached corner blobs visible in the earlier happy-expression render.
- Regenerated the canonical package and rendered the face comparison sheet at `renders/compare/il-teatrino/canonical_hair_face_lod_comparison.png`.

## What inspection showed

- The earlier sheets exposed detached shoulder silhouettes and block-like transitions. The torso-axis correction improved the shoulder contact in the front comparison, though limb joins still pinch and the arms remain separate capped lofts.
- The previous happy mouth used independently moving corner pieces. Their displacement made them look like blobs beside the mouth. Full-width lip forms produced a more continuous smile in the latest sheet.
- Eyes and mouths are still built from stacked rounded forms. Their current shapes read as ovals and overlays, especially at close range. Curved outlines are a small improvement, not a sculpted eyelid, eyeball, or lip surface.
- Hair styles remain collections of rounded volumes. The current comparison is also tightly framed and clips the top of some styles, which makes it harder to judge silhouette and detail.
- The accessory contract checker passes for all 31 hair and face assets, but it checks structural properties and morph names. It does not establish visual quality or that expression deformations look natural.
- The body and accessory changes are generated in separate coordinate conventions. Face props use fixed head-local dimensions, so larger head-shape variation can open visible gaps unless the props receive corresponding fit morphs.

## Recommended remaining work

1. Replace highpoly eyes with fitted, curved upper and lower eyelid rims, a continuous sclera surface, embedded iris and pupil, and small specular highlights. Shape the eyelids to the head surface and make closed, sleepy, wide, happy, and crying morphs move the lid boundary cleanly.
2. Replace the mouth pieces with a single curved opening surface and connected upper and lower lip meshes. Drive smile, sad, open, shout, and smirk from shared mouth-corner and lip-contour controls so no expression separates the corners from the lips.
3. Author hair as head-conforming caps and swept locks with root transitions and distinct strand groups. Give afro and curly styles visible surface variation without changing their outer silhouette abruptly. Keep `hair_length` topology and target naming consistent across LOD0 and LOD1.
4. Fit face pieces to the generated head surface for each supported face-shape morph, then compare front, three-quarter, and profile views at close range. Include neutral and every expression in the visual sheet, and leave enough framing above the head to inspect all hair silhouettes.
5. Continue the body work separately. Join and weight shoulder, elbow, wrist, hip, knee, and ankle transitions, then check the four requested poses and wide-body morph combinations. Current renders still show uncured joint and collision problems.

## Verification record

The canonical generator completed after each recorded generator edit. The hair and face comparison script reported that all 31 assets had UVs, unit normals, descending LOD vertex counts, and matching morph target names across lowpoly, highpoly LOD0, and highpoly LOD1. The final comparison inspected here used the PBR pass. A cel-pass close-up and geometric contact or collision measurements remain outstanding.
