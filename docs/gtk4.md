# GTK 4 migration plan

Keep GTK 3 for this development cycle. First isolate GTK-independent persistence, calendar date selection, focus sessions and MPRIS state behind tests. Record X11 window placement, input shape, drag, CSS and keyboard behavior as acceptance criteria.

Prototype one separate GTK 4 window using event controllers, child setters, drawing functions and GTK 4 CSS. Verify transparent hit regions, Cinnamon work areas, fractional scaling and popup focus before porting individual tiles. Keep the D-Bus action names and JSON formats stable. Run both implementations against isolated XDG directories and compare idle CPU, peak RSS and child cleanup. Treat Wayland placement as a separate compositor integration. Remove GTK 3 only after desktop parity is demonstrated.
