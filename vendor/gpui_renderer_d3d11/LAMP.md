gpui_renderer_d3d11 0.3.0 with one change, in `DirectComposition`: a window whose background is
`WindowBackgroundAppearance::Transparent` draws over its child windows instead of under them. lamp uses it to put
lyrics and controls on top of a music video, which is a browser window of its own.
