use crate::config::Config;
pub fn palette(c: &Config) -> (&str, &str, &str) {
    let same = c.s("background").eq_ignore_ascii_case(c.s("foreground"));
    let rgb = u32::from_str_radix(&c.s("background")[1..], 16).unwrap();
    let light = 299 * (rgb >> 16) + 587 * ((rgb >> 8) & 255) + 114 * (rgb & 255) > 140000;
    if same && light {
        ("#201B28", "#502446", "#203958")
    } else if same {
        ("#F9EDF5", "#F4B8D7", "#A9CBF9")
    } else {
        (c.s("foreground"), c.s("accent"), c.s("secondary"))
    }
}
pub fn css(c: &Config) -> String {
    let (fg, accent, secondary) = palette(c);
    let ink = crate::theme::ink(c.s("background"), accent, fg);
    let on_accent = crate::theme::ink(accent, c.s("background"), fg);
    let (alpha, _) = c.opacities();
    let weight = match c.s("font_weight") {
        "Regular" => 400,
        "Medium" => 500,
        "Bold" => 700,
        _ => 600,
    };
    let heading = (weight + 200).min(900);
    format!(
        r#"
@define-color placeholder_text_color mix({bg}, {fg}, 0.80);
#lunette {{
 background-color: alpha({bg}, {alpha});
 background-image:linear-gradient(to bottom,alpha({pink},{wash}),transparent);
 box-shadow:inset 0 1px alpha({fg}, {line});
 border-radius: {radius}px;
}}
#lunette label, #lunette button, #lunette entry, #lunette textview text {{
 color: {fg};
 font-size: {font}px;
 font-family: "{family}", "Noto Sans", sans-serif;
 font-weight: {weight};
}}
#lunette button {{
 background: transparent;
 border: none;
 box-shadow: none;
 text-shadow: none;
 padding: 3px 7px;
 min-width: 16px;
 min-height: 18px;
 border-radius: 12px;
}}
#lunette button:focus {{outline:2px solid {blue};outline-offset:-2px;}}
#lunette button:active {{background:alpha({pink},0.28);}}
#lunette button:disabled image {{opacity:0.42;}}
#lunette #media scale trough {{min-height:4px;border:none;background:alpha({fg},0.18);}}
#lunette #media scale highlight {{background:{pink};}}
#lunette button:hover {{ background: alpha({blue}, 0.16); }}
#lunette #drag-dots {{color:{blue};}}
#lunette #drag-handle:hover #drag-dots {{color:{pink};background-color:alpha({pink},0.13);border-radius:12px;}}
#lunette #toggle {{padding:0 6px;min-height:0;}}
#lunette #toggle-arrow {{padding:0 10px 0 4px;min-height:0;}}
#lunette #toggle label {{ font-size:{compact}px; color: {ink}; font-weight: {heading}; }}
#lunette #system, #lunette #clock {{ color: {blue}; }}
#lunette #media, #lunette #calendar {{
 background-color: alpha({fg}, 0.07);
 box-shadow:0 2px 4px alpha(#111020,0.09);
 padding: 8px;
 border-radius: 12px;
}}
#lunette #calendar viewport, #lunette #calendar scrolledwindow {{background:transparent; border:none;}}
#lunette #calendar button {{padding: 3px 5px;}}
#lunette #selected-day {{background: {pink};}}
#lunette #selected-day label {{color:{on_accent};font-weight:{heading};}}
#lunette #toggle #now-playing {{color:{fg};font-weight:{weight};}}
#lunette #artist, #lunette #system, #lunette #day label {{font-size:{small}px;color:{blue};}}
#lunette #song {{font-weight:{heading};}}
#lunette button image {{color:{fg};}}
#lunette #album-art {{color:{pink};}}
#lunette #media #play-pause {{background:alpha({pink},0.23);}}
#lunette #tool {{background-color:alpha({fg},0.06);border-radius:13px;padding:10px;}}
#lunette #tabs button {{min-width:54px;padding:5px 6px;transition:background-color {ms}ms ease-out;}}
#lunette #tabs label {{font-size:{small}px;}}
#lunette #tabs button:checked,#lunette #focus-start,#lunette #primary {{background-color:{pink};}}
#lunette #tabs button:checked label,#lunette #focus-start label,#lunette #primary label {{color:{on_accent};font-weight:{heading};}}
#lunette #tool entry,#lunette #tool spinbutton,#lunette #tool combobox button,#lunette #tool textview {{
background:mix({bg},{fg},0.05);border:1px solid alpha({fg},0.18);border-radius:10px;
box-shadow:none;text-shadow:none;color:{fg};font-size:{font}px;min-height:32px;}}
#lunette #tool text,#lunette #tool viewport,#lunette #tool scrolledwindow {{background:transparent;color:{fg};border:none;}}
#lunette #tool entry, #lunette #tool textview text {{caret-color:{pink};}}
#lunette #tool entry:focus, #lunette #tool spinbutton:focus, #lunette #tool textview:focus {{
 border-color:{pink};box-shadow:0 0 0 2px alpha({pink},0.14);
}}
#lunette #tool entry selection, #lunette #tool textview text selection {{background:{blue};color:{bg};}}
#lunette #tool spinbutton entry, #lunette #tool combobox arrow {{
 background:transparent;color:{fg};border:0;box-shadow:none;
}}
#lunette #tool combobox button arrow {{
 -gtk-icon-source:-gtk-icontheme("pan-down-symbolic");
 color:{blue};min-width:16px;min-height:16px;margin-left:6px;
}}
#lunette #tool checkbutton check {{
 background:alpha({blue},0.08);border:1px solid alpha({blue},0.7);border-radius:5px;box-shadow:none;
}}
#lunette #tool checkbutton check:checked {{background:{blue};color:{bg};border-color:{blue};}}
#lunette #tool #task-row {{padding:4px 6px;border-radius:10px;background:alpha({fg},0.05);}}
#lunette #task-row label:disabled {{color:mix({bg},{fg},0.65);}}
#lunette #tool #presets button {{background:alpha({blue},0.11);padding:5px 10px;}}
#lunette #tool #presets button:hover {{background:alpha({blue},0.22);}}
#lunette #presets label, #lunette #caption, #lunette #world-time {{font-size:{small}px;color:{blue};}}
#lunette #task-error {{color:{ink};font-size:{small}px;}}
#lunette #tool #primary, #lunette #tool #focus-start {{padding:6px 12px;border-radius:10px;}}
#lunette #tool #primary:hover, #lunette #tool #focus-start:hover {{background:mix({pink},{blue},0.22);}}
#lunette #tool #delete-task:hover {{background:alpha({pink},0.16);}}
#lunette #tool #delete-task image {{color:{pink};}}
#lunette #tool progressbar text {{font-size:{small}px;}}
#lunette #tool progressbar trough {{background:alpha({fg},0.13);border:none;min-height:5px;}}
#lunette #tool progressbar progress {{background:{pink};border:none;min-height:5px;}}
#lunette #tool progressbar text {{color:{fg};}}
#lunette #countdown {{font-size:36px;font-weight:{heading};color:{ink};}}
#lunette #when,#lunette #toggle #alert {{color:{blue};font-size:{small}px;}}
#mascot, #lunette #mascot {{background:transparent;border:none;box-shadow:none;padding:0;min-width:0;min-height:0;}}
#mascot:hover, #lunette #mascot:hover {{background:alpha({pink},0.10);}}
#lunette #system label {{font-size:{small}px;color:{blue};}}
#lunette #battery label {{color:{pink};font-weight:{heading};}}
#preferences {{background-color:{bg};}}
#preferences > box > buttonbox button {{background:{bg};color:{fg};border-color:alpha({fg},0.2);text-shadow:none;}}
#preferences > box > buttonbox button:hover {{background:mix({bg},{blue},0.18);}}
#preferences label {{font-family:"{family}","Noto Sans",sans-serif;font-weight:{weight};}}
#lunette #toggle:hover {{background-color:alpha({pink},0.15);}}
#lunette #panel-body {{opacity:0;transition:opacity {fade_out}ms ease-out;}}
#lunette #panel-body.open {{opacity:1;transition:opacity {fade_in}ms ease-out;}}
#lunette button {{transition:background-color {ms}ms ease-out;}}
"#,
        fade_in = c.duration(245),
        fade_out = c.duration(155),
        ms = c.duration(175),
        family = c.s("font_family"),
        wash = alpha * 0.065,
        line = alpha * 0.1,
        small = (c.n("font_size") - 1).max(10),
        bg = c.s("background"),
        fg = fg,
        pink = accent,
        blue = secondary,
        compact = c.n("font_size").min((c.n("height") - 8).max(12)),
        font = c.n("font_size"),
        radius = c.n("radius")
    )
}
