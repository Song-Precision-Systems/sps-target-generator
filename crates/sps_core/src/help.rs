//! What each setting does, in a sentence or two. Shown by the info icons.

use crate::model::{FieldId, Style};

pub fn style(s: Style) -> &'static str {
    match s {
        Style::SightIn => "Aim points on a measured grid, for zeroing. Count squares from the aim point to your group to see how far to adjust.",
        Style::DotDrill => "Rows of dots in changing sizes, for precision practice.",
        Style::LoadDev => "One bull per load, labeled with its charge or seating depth, for comparing groups.",
        Style::TallTarget => "Aim at the bottom and dial up. The ticks show whether your scope moves as far as it says.",
        Style::BoxTest => "Aim at the center and dial around the four corners, to check that your scope tracks and returns to zero.",
        Style::MultiBull => "Several ringed bulls on one sheet, for shooting more than one group.",
        Style::AimGrid => "Evenly spaced aim points on a grid.",
        Style::Ladder => "Rulers marked in angles across and down, for measuring holds and adjustments.",
        Style::Steel => "Plates shrunk to look the way full-size steel does at longer distances.",
        Style::PlateRack => "Racks of plates shrunk to look the way they do at extended long range.",
        Style::Blank => "Just the grid, with nothing to aim at.",
    }
}

pub fn card(id: FieldId) -> &'static str {
    match id {
        FieldId::Date => "The day you shot.",
        FieldId::Distance => "Distance to the target.",
        FieldId::TempDa => "Temperature and density altitude.",
        FieldId::Wind => "Wind speed and direction.",
        FieldId::GroupSize => "The size of your group.",
        FieldId::Charge => "Powder weight.",
        FieldId::Velocity => "Bullet speed, usually from a chronograph.",
        FieldId::EsSd => {
            "Extreme spread and standard deviation: how much velocity varies from shot to shot."
        }
        FieldId::Coal => "Cartridge overall length, from base to bullet tip.",
        FieldId::Cbto => {
            "Cartridge base to ogive: length measured to the curve of the bullet, not its tip."
        }
        FieldId::Jump => "How far the bullet sits from the rifling, or into it.",
        FieldId::Primer => "Primer brand and type.",
        FieldId::Shooter => "Who is shooting.",
        FieldId::Rifle => "The rifle used.",
        FieldId::Cartridge => "The cartridge, such as 6.5 Creedmoor.",
        FieldId::Brass => "Brass brand and how many times it has been fired.",
        FieldId::Powder => "Powder brand and type.",
        FieldId::Bullet => "Bullet brand, weight and type.",
        FieldId::Notes => "Room for anything else. Always prints last.",
    }
}

/// Empty for a setting nobody has explained, which the tests don't allow.
pub fn field(id: &str) -> &'static str {
    if id.starts_with("/layout/spots/") {
        return match id.rsplit('/').next() {
            Some("x") => "Distance right of the sheet's center. A minus number is left, so 2 and -2 mirror each other.",
            Some("y") => "Distance below the sheet's center. A minus number is above, so 2 and -2 mirror each other.",
            Some("size") => "How wide this target is. Auto matches the other targets.",
            Some("line") => "Thickness of this target's outline. Auto matches the other targets.",
            Some("shape") => "The shape you aim at on this target. Auto matches the other targets.",
            Some("dot") => "Size of the dot in the middle. Auto matches the other targets. 0 leaves it off.",
            _ => "",
        };
    }
    match id {
        "/units/length" => "Unit for sizes on paper.",
        "/units/distance" => "Unit for the distance to the target.",
        "/units/angle" => "Unit for angles. At 100 yd, 1 MOA is about 1.047 in, 1 MIL is 3.6 in and 1 IPHY is exactly 1 in.",

        "/grid/square" => "Size of one grid square. Type a length, such as 1 in, or an angle, such as 1 MOA.",
        "/grid/divisions" => "How many small squares fit along each side of a square.",
        "/grid/extent" => "Full Sheet draws one grid across the page. Per Target gives each target its own.",
        "/grid/edge" => "What the grid ends on at the edges of the sheet. Squares keep their exact size, so the grid may get a little smaller.",
        "/distance" => "How far away you will shoot. Every angle on the sheet is sized for this distance.",
        "/grid/style" => "How the grid is drawn: lines, dots, crosses, ticks at the edges, or nothing.",
        "/grid/major_every" => "Makes every so many squares a heavier line. 1 makes them all heavy.",
        "/grid/minor_weight" => "Thickness of the small lines inside each square.",
        "/grid/square_weight" => "Thickness of the lines around squares that are not major lines.",
        "/grid/major_weight" => "Thickness of the heavier lines set by Major Every.",
        "/grid/border" => "Draws a frame around the grid.",
        "/grid/border_weight" => "Thickness of the frame around the grid.",
        "/grid/minor_color" => "Color of the small lines, such as #000000.",
        "/grid/major_color" => "Color of the square and major lines, such as #000000.",

        "/paper/size" => "The paper you will print on.",
        "/paper/orientation" => "Turns the page upright or sideways.",
        "/paper/margin" => "Blank space kept around the edge of the page.",
        "/paper/width" => "Width of your paper.",
        "/paper/height" => "Height of your paper.",

        "/layout/rows" => "How many rows of targets. Auto picks what suits the sheet.",
        "/layout/cols" => "How many columns of targets. Auto picks what suits the sheet.",
        "/layout/spacing_x" => "Distance between target centers, side to side. Auto spreads them evenly.",
        "/layout/spacing_y" => "Distance between target centers, up and down. Auto spreads them evenly.",
        "/layout/custom" => "Lets you move and size each target. It starts with the ones on the sheet. Off goes back to rows and columns.",
        "/layout/snap" => "Lines the targets up with the grid wherever there is room.",
        "/layout/auto_centre" => "Centers the targets on the sheet. Turn it off to move them yourself.",
        "/layout/offset_x" => "Moves the targets right. A minus number moves them left.",
        "/layout/offset_y" => "Moves the targets down. A minus number moves them up.",
        "/layout/numbering" => "Prints a number above or below each target.",
        "/layout/line_weight" => "Thickness of the target's own lines, such as rings and ticks.",
        "/layout/text_size" => "Size of the labels printed on the target.",

        "/aim/shape" => "The shape you aim at.",
        "/aim/size" => "How wide the aim point is. Type a length or an angle.",
        "/aim/weight" => "Thickness of the aim point's outline.",
        "/aim/filled" => "Prints the aim point solid instead of as an outline.",
        "/aim/dot" => "Size of the dot in the middle of the aim point. 0 leaves it off.",
        "/aim/centre/shape" => "The shape of the aim point in the middle. Auto matches the ones around it.",
        "/aim/centre/size" => "How wide the aim point in the middle is. Auto matches the ones around it, and they stay where they are.",
        "/aim/centre/line" => "Thickness of the outline of the aim point in the middle. Auto matches the ones around it.",
        "/aim/centre/dot" => "Size of the dot inside the aim point in the middle. Auto matches the ones around it. 0 leaves it off.",
        "/ink" => "Color of everything except the grid, such as #000000.",

        "/options/sight/fill" => "Fills the sheet with aim points. Off prints just one.",
        "/options/sight/cross" => "Draws heavier lines through the center of the sheet, or of each target's own grid.",
        "/options/sight/cross_weight" => "Thickness of the center cross.",

        "/options/sight/zero" => "Aim at the center and hit this dot to be zeroed farther out. Set Distance to how far away this sheet will be.",
        "/options/sight/zero_dot" => "Size of the zeroing dot.",
        "/options/sight/scope_height" => "Center of the barrel to the center of the scope. Within a quarter inch is close enough.",
        "/options/sight/speed" => "How fast the bullet leaves the barrel. It is usually on the ammo box.",
        "/options/sight/zero_distance" => "The distance you want to be zeroed at. Confirm your zero there, since the dot only gets you close.",

        "/options/dots/largest" => "Size of the biggest dot.",
        "/options/dots/smallest" => "Size of the smallest dot.",
        "/options/dots/step" => "How much each size changes from the last. Auto uses even steps from largest to smallest.",
        "/options/dots/order" => "Whether the size changes by row or by dot, and which way.",
        "/options/dots/number_side" => "Prints the numbers above or below the dots.",

        "/options/load/kind" => "What changes from load to load: powder charge or seating depth.",
        "/options/load/charge_start" => "Powder charge printed on the first bull. Always work from published load data.",
        "/options/load/charge_step" => "How much the charge changes from one bull to the next.",
        "/options/load/unit" => "Weigh powder in grains or grams.",
        "/options/load/seat_start" => "Cartridge length printed on the first bull.",
        "/options/load/seat_step" => "How much the length changes from one bull to the next.",
        "/options/load/bull" => "Width of each bull's outer ring.",
        "/options/load/rings" => "How many rings each bull has.",
        "/options/load/shots" => "Shots at each load. 0 leaves the shot numbers off.",
        "/options/load/round_robin" => "Numbers the shots so you fire one at each load in turn. Off finishes one load before the next.",
        "/options/load/fields" => "Moves boxes such as Velocity from the data card to under each load.",
        "/options/load/label_side" => "Prints the load above or below its bull.",

        "/options/tall/tick" => "Distance between ticks. Match it to the amount you will dial.",
        "/options/tall/range" => "How many ticks to print. Auto fills the sheet.",
        "/options/tall/line_height" => "Length of the vertical line. Auto runs it to the last tick.",
        "/options/tall/label_every" => "Labels every so many ticks. These are the wider ones.",
        "/options/tall/tick_width" => "Width of the plain ticks.",
        "/options/tall/major_width" => "Width of the labeled ticks.",
        "/options/tall/line_weight" => "Thickness of the vertical line.",

        "/options/box/size" => "Distance from corner to corner along one side.",
        "/options/box/start" => "The corner you dial to first.",
        "/options/box/turn" => "Which way you go around the box.",
        "/options/box/ring" => "Size of the ring at each corner. 0 leaves them off.",
        "/options/box/zero_mark" => "Adds a last step that dials back to the center.",
        "/options/box/labels" => "Prints what to dial at each corner.",
        "/options/box/clicks" => "Adds the number of clicks to each label.",
        "/options/box/click" => "How far one click moves your scope, such as 0.25 MOA or 0.1 MIL.",
        "/options/box/text_1" => "Your own label for the first corner. Auto prints what to dial.",
        "/options/box/text_2" => "Your own label for the second corner. Auto prints what to dial.",
        "/options/box/text_3" => "Your own label for the third corner. Auto prints what to dial.",
        "/options/box/text_4" => "Your own label for the fourth corner. Auto prints what to dial.",

        "/options/bull/count" => "How many bulls to print. Auto fits what the sheet has room for.",
        "/options/bull/pattern" => "How the bulls are arranged.",
        "/options/bull/spacing" => "Distance between bull centers. Auto spreads them evenly.",
        "/options/bull/outer" => "Width of the biggest ring.",
        "/options/bull/inner" => "Width of the smallest ring.",
        "/options/bull/rings" => "How many rings each bull has, evenly spaced.",

        "/options/ladder/tick" => "Distance between ticks.",
        "/options/ladder/range" => "How many ticks each way from the center. Auto fills the sheet.",
        "/options/ladder/label_every" => "Labels every so many ticks.",
        "/options/ladder/halves" => "Adds a shorter tick halfway between each pair.",
        "/options/ladder/horizontal" => "Draws the ruler going across.",
        "/options/ladder/vertical" => "Draws the ruler going up and down.",
        "/options/ladder/tick_width" => "How long each tick is, from end to end.",

        "/options/steel/shape" | "/options/rack/shape" => "The shape of the plates.",
        "/options/steel/plate" | "/options/rack/plate" => "Height of the full-size plate you want to copy.",
        "/options/steel/sim_start" | "/options/rack/sim_start" => "The first distance to imitate. Plates are shrunk to look that far away.",
        "/options/steel/sim_step" | "/options/rack/sim_step" => "How much farther each following distance is.",
        "/options/steel/sims" | "/options/rack/sims" => "How many distances to imitate.",
        "/options/steel/per_row" | "/options/rack/per_row" => "How many plates in each row. Auto fits what the sheet has room for.",
        "/options/rack/beam" => "Draws the bar the plates hang from.",
        "/options/steel/filled" | "/options/rack/filled" => "Prints the plates solid instead of as outlines.",
        "/options/steel/labels" | "/options/rack/labels" => "Prints the imitated distance under each row.",

        "/sheet/title" => "Name at the top of the sheet. Auto uses the target's name.",
        "/sheet/show_title" => "Prints the title at the top of the sheet.",
        "/sheet/show_distance" => "Prints your distance at the top of the sheet.",
        "/sheet/scale_note" => "Prints what one grid square equals at your distance.",
        "/sheet/small_note" => "Adds the size of the small squares to the scale note.",
        "/sheet/scale_bars" => "Prints 1 in and 25 mm bars. Measure them to check that the sheet printed at the right size.",
        "/sheet/footer_note" => "Text at the bottom of the sheet.",
        "/sheet/rule_weight" => "Thickness of the line under the header. Scale bars, crop marks and alignment marks get thinner with it.",
        "/sheet/crop_marks" => "Adds corner marks that show where to trim.",

        "/tile/on" => "Splits one large target across several sheets that you tape together.",
        "/tile/width" => "Width of the finished target.",
        "/tile/height" => "Height of the finished target.",
        "/tile/overlap" => "How much neighboring sheets share, so there is room to tape them.",
        "/tile/marks" => "Prints marks for lining the sheets up.",

        "/card/on" => "Prints the boxes for your notes at the bottom of the sheet.",
        "/card/fill_date" => "Prints today's date in the Date box.",
        "/card/fill_distance" => "Prints your distance in the Distance box.",
        "/card/row_height" => "Height of each row of boxes.",
        "/card/notes_height" => "Height of the Notes box when it has a row to itself.",
        "/card/weight" => "Thickness of the lines around the boxes.",

        "/export/format" => "PDF is best for printing. PNG is a picture. SVG is for editing in drawing programs.",
        "/export/dpi" => "Sharpness of the picture, in dots per inch. Higher is sharper and makes a larger file.",
        "/export/copies" => "How many copies of the target to make.",
        "/export/name" => "Name for saved files. {Style}, {Distance} and {YYYY-MM-DD} are filled in for you.",
        "/export/open_after" => "Opens the file as soon as it is saved.",
        "/export/ladder_pages" => "How many sheets to make. Each one carries on from the last load.",
        _ => "",
    }
}
