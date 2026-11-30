# Grafcet (grafcet.exe, Delphi) — mechanics sheet

All addresses are in D:\Grafcet\grafcet.exe (image base 0x400000, CODE 0x401000..0x495850).
Forms were decoded from the RCDATA resources TFORM1..TFORM6 and TABOUTBOX (binary DFM).

## Data model
* `tableau : array[-1..51, -1..41] of Contenu` at 0x498c50 (row stride 0x19b3 = 43*153, col stride 0x99 = 153).
  (maxligne = 50, maxcolonne = 40; array is `[-1..maxligne+1, -1..maxcolonne+1]`.)
* `Contenu = record Quoi: byte; Drapeau: boolean; Texte: string[150]; end` = 153 bytes
  (text clamp 0x96 = 150 seen in 0x48881c, 0x4857c4).
* Empty cell: Quoi = `Rien` (byte const at 0x4978c0, = 100 per person's source), text '' , Drapeau false.
  Clear routine 0x48c3d4 loops col 0..40, row 0..50.
* Visible grid: DrawGrid 40 cols x 50 rows, row 0 / col 0 forced to width/height 0 (FormCreate 0x48c4dc,
  layout 0x485070). Grid cell (row, col) == tableau[row, col].

## File formats
* `.g7t` (Sauvegarder 0x490180, Lire2click 0x4927f4): raw BlockWrite of the whole tableau,
  0x5520f = 348687 bytes (53 rows x 43 cols x 153). Before saving, cells whose Quoi = Rien get text '' and Drapeau false.
  Save dialog: filter "Grafcet|*.g7t", ChangeFileExt(name, '.g7t').
* `.arh` (Lire1Click 0x4903d4, "ancien format"): 0x125c7 = 75207 bytes = 53 x 43 x 33 bytes
  (`Quoi: byte; Drapeau: boolean; Texte: string[30]`), same [-1..51,-1..41] layout. Rows 0..50 / cols 0..40
  are copied (Quoi, Texte); Drapeau is reset to false.
* `.arg` (person's source, oldest): `array[0..50, 0..40] of (Quoi: byte; Texte: string[20])` = 51*41*22 = 46002 bytes
  (not read by this exe; supported in the rebuild as a bonus, estimated from the person's source).
* Opening while modified: MessageDlg "Sauver le fichier ?" Yes/No/Cancel (Cancel aborts, Yes saves first).

## Cell codes (Quoi) — DrawCell 0x489c78, segment primitive 0x4892c4
Rect = cell rect (L,T,R,B), xm = L+(R-L)/2, ym = T+(B-T)/2. Line = MoveTo/LineTo (last pixel excluded).
Background: fixed cell 0xF0FBFF (cream), selected: green 0x00FF00 (red 0x0000FF.. i.e. RGB(255,0,0) when `coller` flag), else white.
Pen/Font colour black (0x4953d4(0)).

Pieces (code → drawing) and which Quoi get them:
* code 1 (12h)  Line(xm,ym → xm,T-1): Quoi {1,3,5,7,9,11,13,15,23,28,29,57,60}
* code 2 (3h)   Line(xm,ym → R+1,ym): {2,3,6,7,10,11,14,15,30,58}
* code 4 (6h)   Line(xm,ym → xm,B+1): {4..7,12..15,23,27,29,57,60}
* code 8 (9h)   Line(xm,ym → L-1,ym): {8..15,30,58}
* code 19 double left: Line(xm,ym-2 → L-1,ym-2), Line(xm,ym+2 → L-1,ym+2): {16,17,18,19,21,61}
* code 20 double right: same towards R+1: {16,17,18,20,21,61}
* code 11 (T2 up) Line(xm,ym-2 → xm,T-1): {17,21}
* code 12 (T2 down) Line(xm,ym+2 → xm,B+1): {18,21}
* code 23 transition bar Line(xm-9,ym → xm+9,ym): {23,27,28}
* 29 '^' Arrow(xm, T+9, pi/2); 30 '<' Arrow(L+10, ym, pi); 57 Arrow(xm, B-10, 3pi/2); 58 Arrow(R-10, ym, 0)
* 61 double arrow Moe: polyline (R-6,ym-8),(R+2,ym),(R-6,ym+8)
* 63 Masse: Line(L-1,ym → R,ym), Line(xm,ym → xm,T-1), hatch x=L+4 step 6 while x<R+3: Line(x,ym → x-6,ym+6)
* Boxes 0x48881c: {22,24,25,50,52,54,56,62}; Text 0x4857c4: {26,53,59}; 55 sommateur 0x4870bc; 60 croisement 0x487550.

Arrow head 0x484694 (when "triangular" pref 0xaafab8 off): filled black polygon
 P1=(x+r(10cos a), y-r(10 sin a)), P2=(x-r(5 sin a), y-r(5 cos a)), P3=(x+r(2cos a), y-r(2 sin a)), P4=(x+r(5 sin a), y+r(5cos a)).
 Constants 10.0, 5.0, 2.0 at 0x484b9c.

Boxes 0x48881c (L,T,R,B cell rect):
* 62 bulle: RoundRect(L-1,T-1,R,B+1, h-1,h-1) (h = B-T) ; others Rectangle(L-1,T-1,R,B)
* 24/54/56: inner Rectangle(L+2,T+2,R-3,B-3)
* 25 macro: Rectangle(L-1,T-1,R,T+3) and Rectangle(L-1,B-4,R,B)
* 52 encapsulante: 4 corner diagonals of 9 px; 54: corner diagonals 3..7 px inside inner box
* Text centred: x = L + 1 + (ColWidth - TextWidth)/2, y = T + 4
* Token (Drapeau, active step) for {22,24,25,52,54}: 3x3 filled square at ((L+R)/2, B-6) (0x484c10)
Text cells 0x4857c4: TextOut(L, T+3, text); for 59 only first 3 chars are drawn in the grid.

## Auto layout 0x485070 (column widths / row heights from content)
Col width (cols 0..39) = max(DefaultColWidth, per row: {22,24,25,50,52,54,56,62}: textW+14; {26,53}: textW+3;
55: TextExtent("Pg").h+8; 59: width(first char)+8). Row height = max(DefaultRowHeight, per col:
{22,24,25,26,50,52,53,54,56,62}: textH+8; {55,59}: TextExtent("Pg").h+8). Cell rects accumulate with 1px grid line.

## Arc connectivity ArcCode(row,col) 0x48c7ac
Quoi 1..13: code = 8*[left in A] + 2*[right in B] + 1*[up in C] + 4*[down in D]
 A {2,3,6,7,10,11,14,15,22,24,25,30,52,54,55,56,58,60,62}
 B {8..15,22,24,25,30,50,52,54,55,56,58,60,62}
 C {4..7,12..15,18,21..25,27,29,52,54,55,56,57,60,62}
 D {1,3,5,7,9,11,13,15,17,21..25,28,29,52,54,55,56,57,60,62,63}
Quoi 16..18,21 (parallel bars): up in E {4..7,12..15,18,21,23,27,52,54..57}, down in F {1,3,5,7,9,11,13,15,17,21,22,23,28,52,54..57}
 → both 21, up 17, down 18, none 16.
Arc button 0x48cb90: one row selected → cells = 10 then ArcCode; one column → cells = 5 (or 21 on bars 16..18/21) then ArcCode (also recomputes the bar cell just above).

## Main window (TFORM1 resource, decoded)
* Form 885 x 718 (outer), Font Arial 11 px (Font.Height -11). Menu: Fichier / Préférences / Esquisse / A propos.
* Panel3 (top, 17 px): "Un double click sur les cases non-vides permet de les modifier".
* Panel1 (left, 113 px): BitBtn3 "Résultat" (0,0,113,33, red) toggles to "Edition"; Panel2 at (0,32) 113x561 holds:
  +(0,0,57,25) -(56,0,57,25) red 19 px; Label1 (0,24) / Label2 (3,40) red; red arrows SB1 up (48,56), SB2 left (16,80),
  SB4 right (80,80), SB3 down (48,96); Copier/Coller (0,128,73); Effacer (72,128,41); Défaire (0,152,57); Refaire (56,152,57);
  Etape complète (0,192,113,33) green; Action supplémentaire (0,224); Condition d'action (0,248); Transition (0,272,57);
  // (0,296,41); Croisement (0,320,65) teal; green arrows SB6 '^' (72,272), SB5 '<' (56,296), SB7 '>' (88,296), SB8 'v' (72,320);
  Arc (0,352,113) teal; Boite (0,384,57) / Texte (56,384,57) blue; Sommateur (0,408,113) blue; Texte hors case (0,440) purple;
  Cadre (-8,464,81) purple; SB9 '⇒' (80,464,39); Bulle (-8,504,65) / Masse (64,504,49) maroon.
* Drawgrid1 (alClient): 40 cols x 50 rows, DefaultColWidth 16, DefaultRowHeight 12, Color clCream (255,251,240) outside the cells,
  Font **Arial Bold 21 px** (Font.Height -21), options goRangeSelect, goDrawFocusSelected, col/row sizing. Grid lines (192,192,192)
  measured on the person's screenshot; fixed row/col lines black.
* + / - (BitBtn4Click 0x4942f4 / BitBtn5Click 0x4943fc): grid font height +1 up to 50 px / -1 down to 8 px.
* Mouse wheel (FormMouseWheel 0x492770): ScrollBox1 position ∓5.
* Nouveau (0x49084c): if modified MessageDlg "Sauver le fichier ?" (Oui/Non/Annuler; Oui saves first, Annuler stops);
  then PushUndo, clear, modified := false. FormCloseQuery 0x4907a0: same question before quitting.
* InputQuery prompts (caption empty): Boite/Bulle/Texte hors case "Texte :"; Sommateur "_ (souligné),+ (plus),- (moins) à : 12h, 9h , 6h, 3h".

## Dialogs (TFORM2..6 resources)
* Form2 "Etape" 360x436 — prefill in EtapecompClick 0x48d790: radio from Quoi (22 simple, 24 initiale, 25 macro, 52 encapsulante,
  54 encapsulante initiale, else simple); Edit1 = text when Quoi in {22,24,25,52,54}; Edit2 = text of (r,c+2) when its Quoi in {22,50,56};
  Edit3 = text of (r+1,c+2) when (r+1,c) in {23,28} and (r+1,c+2)=26; Forçage = (r,c+2)=56; Simple = (r+1,c)=23; Puits = (r+1,c)=28;
  Active = Drapeau. PushUndo happens before the dialog opens.
* Form3 "Transition" 242x281, Form4 "Condition" 201x91, Form5 397x253 ("Action": buttons | _ ¯ @ \ ; "Texte": _ ¯ and the hint
  "_ = Flèche bas , ¯ = Flèche haut"), Form6 "Grafcet" 173x85 SpinEdit 2..10 "Combien d'étapes ? :", AboutBox "Grafcet" "09/10/09".

## Display in the grid vs. Résultat
* Grid (Drawgrid1DrawCell): actions 50/56 are boxes like steps (0x48881c, 56 with an inner rectangle); texts 26/53 are written as typed
  at (L, T+3) (0x4857c4); 59 shows its first 3 characters.
* Résultat (BitBtn3Click 0x49145c): white 1500x1500 Image1 in a scroll box; actions drawn by 0x487c78 (separators '|', kinds ¯ _ @ \),
  receptivities by 0x48591c (edge arrows, underlined "1").
