//! AWT objects live in the server's WasmGC instance. Only presentation data
//! and component IDs cross the WebSocket boundary.
use super::*;
use crate::wasm::bytecode::{
    NIL, Value, beans,
    documents::{cast, field},
};
pub(in crate::wasm::bytecode) mod bag;
mod canvas;
pub(in crate::wasm::bytecode) use canvas::paintable;
mod controls;
mod display;
mod options;
use controls::Operation as Control;
use options::Operation as Options;
const BASE: u32 = FIELDS.len() as u32;
mod geometry;
mod layout;
mod measurement;
mod menu;
mod scroll;
mod window;
pub(in crate::wasm::bytecode) use display::Display;
use geometry::Operation as Geo;
pub(in crate::wasm::bytecode) use layout::init_panel;
use scroll::Operation as Scroll;

const COMPONENT: Builtin = Builtin::Desktop(Component);
pub(in crate::wasm::bytecode) const ACTIVE: u32 = FIELDS.len() as u32 + 1;
const APPLET: Builtin = Builtin::Beans(beans::Class::Applet);
const LISTENER: Builtin = Builtin::Desktop(ActionListener);
const LINK: Builtin = Builtin::Desktop(ActionLink);
const WINDOW_EVENT: &str = "(Ljava/awt/event/WindowEvent;)V";
const ACTION: &str = "(Ljava/awt/event/ActionEvent;)V";
const TEXT: u32 = 0;
const PARENT: u32 = 1;
const FIRST: u32 = 2;
const LAST: u32 = 3;
const NEXT: u32 = 4;
const LISTENERS: u32 = 5;
const COMMAND: u32 = 6;
const ID: u32 = 7;
const X: u32 = 8;
const Y: u32 = 9;
const WIDTH: u32 = 10;
const HEIGHT: u32 = 11;
const HIDDEN: u32 = 12;
const DISABLED: u32 = 13;
const LAYOUT: u32 = 14;
pub(in crate::wasm::bytecode) const CONTEXT: u32 = 15;
const CHECKED: u32 = 16;
const COLUMNS: u32 = 17;
const REGION: u32 = 18;
const COUNT: u32 = 19;
const BAR: u32 = 20;
const POPUP: u32 = 21;
const ITEMS: u32 = 22;
const SHORTCUT: u32 = 23;
const POSITIONED: u32 = 24;
const CARD_NAME: u32 = 25;
const MEASURED: u32 = 26;
const PREFERRED: u32 = 27;
const MINIMUM: u32 = 28;
const ORIENTATION: u32 = 29;
const WHEEL: u32 = 30;
const FONT: u32 = 31;
const MENU: Builtin = Builtin::Desktop(MenuComponent);
const ITEM: &str = "(Ljava/awt/event/ItemEvent;)V";
pub(in crate::wasm::bytecode) const FIELDS: &[ValType] = &[
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
    ValType::I32,
    ValType::I32,
    ValType::I32,
    ValType::I32,
    ValType::I32,
    ValType::I32,
    ValType::I32,
    PAYLOAD, // layout
    PAYLOAD, // accessible context
    ValType::I32,
    ValType::I32,
    PAYLOAD,      // border region
    ValType::I32, // number of children
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
    ValType::I32, // explicit location
    PAYLOAD,      // card name
    PAYLOAD,      // measured rectangle, independent of requested CSS size
    PAYLOAD,      // preferred dimension
    PAYLOAD,      // minimum dimension
    PAYLOAD,      // orientation
    PAYLOAD,      // mouse wheel listeners
    PAYLOAD,      // font
    PAYLOAD,      // last painted ARGB pixels
    ValType::I32, // display pass
    ValType::I32, // surface width
    ValType::I32, // surface height
    ValType::I32, // invalidation mode
    ValType::I32, // clip x
    ValType::I32, // clip y
    ValType::I32, // clip width
    ValType::I32, // clip height
    ValType::I64, // repaint deadline in monotonic milliseconds
];

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Init(bool, bool),
    TextInit(bool),
    CheckInit,
    Accessible(&'static str),
    Empty,
    Abstract,
    Add,
    Constrained(bool),
    Listen(u32),
    MenuOp(menu::Operation),
    Flow(u32),
    Grid(u32),
    GridAxis(u32),
    Card(layout::Card),
    Bag(bag::Operation),
    WindowOp(window::Operation),
    Set(u32, u32),
    Get(u32),
    Geometry(Geo),
    Scroll(Scroll),
    Control(Control),
    Options(Options),
    Synchronize,
    Repaint(u32, bool),
    Units,
    MousePoint,
    Later,
    DispatchThread,
    Measure(measurement::Query),
    Constant(i32),
    DimensionArg,
    Flag(u32, bool),
    ActionCommand,
}

impl Method {
    runtime_methods! {
        [pub(in crate::wasm::bytecode::desktop) fn] class, name, descriptor => Self;
        (Canvas, "<init>", "()V") => Self::Empty,
        (Canvas, "getAccessibleContext", "()Ljavax/accessibility/AccessibleContext;") => Self::Accessible("CANVAS"),
        (Component, "paint", "(Ljava/awt/Graphics;)V") => Self::Empty,
        (Component, "repaint", "()V") => Self::Repaint(0, false),
        (Component, "repaint", "(J)V") => Self::Repaint(0, true),
        (Component, "repaint", "(IIII)V") => Self::Repaint(1, false),
        (Component, "repaint", "(JIIII)V") => Self::Repaint(2, true),
        (Component, "setFont", "(Ljava/awt/Font;)V") => Self::Set(FONT,1),
        (Component, "getFont", "()Ljava/awt/Font;") => Self::Get(FONT),
        (Component, "addMouseWheelListener", "(Ljava/awt/event/MouseWheelListener;)V") => Self::Listen(WHEEL),
        (MouseWheelListener, "mouseWheelMoved", "(Ljava/awt/event/MouseWheelEvent;)V") => Self::Abstract,
        (InputEvent, "getModifiersEx", "()I") => Self::Get(2),
        (MouseEvent, "getX", "()I") => Self::Get(3),
        (MouseEvent, "getY", "()I") => Self::Get(4),
        (MouseEvent, "getPoint", "()Ljava/awt/Point;") => Self::MousePoint,
        (MouseWheelEvent, "getScrollType", "()I") => Self::Get(5),
        (MouseWheelEvent, "getScrollAmount", "()I") => Self::Get(6),
        (MouseWheelEvent, "getWheelRotation", "()I") => Self::Get(7),
        (MouseWheelEvent, "getPreciseWheelRotation", "()D") => Self::Get(8),
        (MouseWheelEvent, "getUnitsToScroll", "()I") => Self::Units,
        (Component, "validate", "()V") => Self::Synchronize,
        (Container, "doLayout" | "layout", "()V") => Self::Synchronize,
        (GridBagLayout | GridLayout | CardLayout | BorderLayout | FlowLayout, "layoutContainer", "(Ljava/awt/Container;)V") => Self::Synchronize,
        (EventQueue,"invokeLater","(Ljava/lang/Runnable;)V") => Self::Later,
        (EventQueue,"isDispatchThread","()Z") => Self::DispatchThread,
        (Container,"remove","(Ljava/awt/Component;)V") => Self::MenuOp(menu::Operation::Remove),
        (Container,"remove","(I)V") => Self::MenuOp(menu::Operation::RemoveIndex),
        (Container,"getComponent","(I)Ljava/awt/Component;") => Self::MenuOp(menu::Operation::At),
        (CheckboxGroup,"<init>","()V") => Self::Empty,
        (CheckboxGroup,"getSelectedCheckbox" | "getCurrent","()Ljava/awt/Checkbox;") => Self::Get(0),
        (CheckboxGroup,"setSelectedCheckbox" | "setCurrent","(Ljava/awt/Checkbox;)V") => Self::Control(Control::SelectRadio),
        (Checkbox,"<init>","(Ljava/lang/String;Ljava/awt/CheckboxGroup;Z)V") => Self::Control(Control::Radio(2)),
        (Checkbox,"<init>","(Ljava/lang/String;ZLjava/awt/CheckboxGroup;)V") => Self::Control(Control::Radio(3)),
        (Checkbox,"getCheckboxGroup","()Ljava/awt/CheckboxGroup;") => Self::Get(BASE),
        (Checkbox,"setState","(Z)V") => Self::Control(Control::Check),
        (TextArea,"<init>","()V") => Self::Control(Control::Area(false,0)),
        (TextArea,"<init>","(Ljava/lang/String;)V") => Self::Control(Control::Area(true,0)),
        (TextArea,"<init>","(II)V") => Self::Control(Control::Area(false,2)),
        (TextArea,"<init>","(Ljava/lang/String;II)V") => Self::Control(Control::Area(true,2)),
        (TextArea,"<init>","(Ljava/lang/String;III)V") => Self::Control(Control::Area(true,3)),
        (TextArea,"append" | "appendText","(Ljava/lang/String;)V") => Self::Control(Control::Append),
        (TextArea,"getRows","()I") => Self::Get(BASE),
        (TextArea,"setRows","(I)V") => Self::Set(BASE,1),
        (TextArea,"getScrollbarVisibility","()I") => Self::Get(BASE+1),
        (TextComponent,"addTextListener","(Ljava/awt/event/TextListener;)V") => Self::Listen(ITEMS),
        (TextListener,"textValueChanged","(Ljava/awt/event/TextEvent;)V") => Self::Abstract,
        (Choice,"<init>","()V") => Self::Options(Options::Init(0)),
        (AwtList,"<init>","()V") => Self::Options(Options::Init(0)),
        (AwtList,"<init>","(I)V") => Self::Options(Options::Init(1)),
        (AwtList,"<init>","(IZ)V") => Self::Options(Options::Init(2)),
        (Choice,"getAccessibleContext","()Ljavax/accessibility/AccessibleContext;") => Self::Accessible("COMBO_BOX"),
        (AwtList,"getAccessibleContext","()Ljavax/accessibility/AccessibleContext;") => Self::Accessible("LIST"),
        (Choice | AwtList,"add" | "addItem","(Ljava/lang/String;)V") => Self::Options(Options::Add),
        (Choice | AwtList,"getItemCount" | "countItems","()I") => Self::Get(COUNT),
        (Choice | AwtList,"getItem","(I)Ljava/lang/String;") => Self::Options(Options::Item),
        (Choice | AwtList,"getSelectedIndex","()I") => Self::Options(Options::Index),
        (Choice | AwtList,"getSelectedItem",STRING) => Self::Options(Options::Selected),
        (Choice | AwtList,"select","(I)V") => Self::Options(Options::Select(true)),
        (Choice | AwtList,"removeAll","()V") => Self::Options(Options::Clear),
        (AwtList,"deselect","(I)V") => Self::Options(Options::Select(false)),
        (AwtList,"getSelectedItems","()[Ljava/lang/String;") => Self::Options(Options::Items),
        (AwtList,"getRows","()I") => Self::Get(COLUMNS),
        (AwtList,"isMultipleMode","()Z") => Self::Get(BASE+2),
        (Scrollbar,"<init>","()V") => Self::Control(Control::Bar(0)),
        (Scrollbar,"<init>","(I)V") => Self::Control(Control::Bar(1)),
        (Scrollbar,"<init>","(IIIII)V") => Self::Control(Control::Bar(5)),
        (Scrollbar,"getAccessibleContext","()Ljavax/accessibility/AccessibleContext;") => Self::Accessible("SCROLL_BAR"),
        (Scrollbar,"getOrientation","()I") => Self::Get(BASE),
        (Scrollbar,"getValue","()I") => Self::Get(BASE+1),
        (Scrollbar,"getVisibleAmount" | "getVisible","()I") => Self::Get(BASE+2),
        (Scrollbar,"getMinimum","()I") => Self::Get(BASE+3),
        (Scrollbar,"getMaximum","()I") => Self::Get(BASE+4),
        (Scrollbar,"setValues","(IIII)V") => Self::Control(Control::Values),
        (Scrollbar,"setValue","(I)V") => Self::Control(Control::Value),
        (Scrollbar,"getUnitIncrement" | "getLineIncrement","()I") => Self::Get(BASE+5),
        (Scrollbar,"getBlockIncrement" | "getPageIncrement","()I") => Self::Get(BASE+6),
        (Scrollbar,"setUnitIncrement" | "setLineIncrement","(I)V") => Self::Control(Control::Increment(BASE+5)),
        (Scrollbar,"setBlockIncrement" | "setPageIncrement","(I)V") => Self::Control(Control::Increment(BASE+6)),
        (Scrollbar,"addAdjustmentListener","(Ljava/awt/event/AdjustmentListener;)V") => Self::Listen(ITEMS),
        (Adjustable,"getUnitIncrement" | "getBlockIncrement","()I") => Self::Abstract,
        (Adjustable,"setUnitIncrement" | "setBlockIncrement","(I)V") => Self::Abstract,
        (ScrollPaneAdjustable,"getUnitIncrement","()I") => Self::Get(4),
        (ScrollPaneAdjustable,"getBlockIncrement","()I") => Self::Get(5),
        (ScrollPaneAdjustable,"setUnitIncrement","(I)V") => Self::Control(Control::Increment(4)),
        (ScrollPaneAdjustable,"setBlockIncrement","(I)V") => Self::Control(Control::Increment(5)),
        (ScrollPane, "<init>", "()V") => Self::Scroll(Scroll::Init(false)),
        (ScrollPane, "<init>", "(I)V") => Self::Scroll(Scroll::Init(true)),
        (ScrollPane, "getAccessibleContext", "()Ljavax/accessibility/AccessibleContext;") => Self::Accessible("SCROLL_PANE"),
        (ScrollPane, "getScrollbarDisplayPolicy", "()I") => Self::Get(scroll::POLICY),
        (ScrollPane, "getHAdjustable", "()Ljava/awt/Adjustable;") => Self::Get(scroll::H),
        (ScrollPane, "getVAdjustable", "()Ljava/awt/Adjustable;") => Self::Get(scroll::V),
        (ScrollPane, "getScrollPosition", "()Ljava/awt/Point;") => Self::Scroll(Scroll::Position),
        (ScrollPane, "setScrollPosition", "(II)V") => Self::Scroll(Scroll::Move(false)),
        (ScrollPane, "setScrollPosition", "(Ljava/awt/Point;)V") => Self::Scroll(Scroll::Move(true)),
        (ScrollPane, "isWheelScrollingEnabled", "()Z") => Self::Flag(scroll::NO_WHEEL,false),
        (ScrollPane, "setWheelScrollingEnabled", "(Z)V") => Self::Flag(scroll::NO_WHEEL,true),
        (Adjustable, "getOrientation" | "getValue", "()I") => Self::Abstract,
        (Adjustable, "setValue", "(I)V") => Self::Abstract,
        (Adjustable, "addAdjustmentListener", "(Ljava/awt/event/AdjustmentListener;)V") => Self::Abstract,
        (ScrollPaneAdjustable, "getOrientation", "()I") => Self::Get(1),
        (ScrollPaneAdjustable, "getValue", "()I") => Self::Get(2),
        (ScrollPaneAdjustable, "setValue", "(I)V") => Self::Scroll(Scroll::Value),
        (ScrollPaneAdjustable, "addAdjustmentListener", "(Ljava/awt/event/AdjustmentListener;)V") => Self::Listen(3),
        (AdjustmentListener, "adjustmentValueChanged", "(Ljava/awt/event/AdjustmentEvent;)V") => Self::Abstract,
        (AdjustmentEvent, "getValue", "()I") => Self::Get(2),
        (AdjustmentEvent, "getAdjustable", "()Ljava/awt/Adjustable;") => Self::Get(0),
        (AdjustmentEvent, "getAdjustmentType", "()I") => Self::Constant(5),
        (AdjustmentEvent, "getValueIsAdjusting", "()Z") => Self::Constant(0),
        (Frame, "<init>", "()V") => Self::Init(true, false),
        (Frame, "<init>", "(Ljava/lang/String;)V") => Self::Init(true, true),
        (Button | Label | TextField | Checkbox, "<init>", "()V") => Self::Init(false, false),
        (Button | Label | TextField | Checkbox, "<init>", "(Ljava/lang/String;)V") => Self::Init(false, true),
        (TextField, "<init>", "(I)V") => Self::TextInit(false),
        (TextField, "<init>", "(Ljava/lang/String;I)V") => Self::TextInit(true),
        (Checkbox, "<init>", "(Ljava/lang/String;Z)V") => Self::CheckInit,
        (Checkbox | CheckboxMenuItem, "getState", "()Z") => Self::Get(CHECKED),
        (CheckboxMenuItem, "setState", "(Z)V") => Self::Set(CHECKED,1),
        (TextArea | TextField, "getColumns", "()I") => Self::Get(COLUMNS),
        (TextArea | TextField, "setColumns", "(I)V") => Self::Set(COLUMNS,1),
        (Frame, "getAccessibleContext", "()Ljavax/accessibility/AccessibleContext;") => Self::Accessible("FRAME"),
        (Button, "getAccessibleContext", "()Ljavax/accessibility/AccessibleContext;") => Self::Accessible("PUSH_BUTTON"),
        (TextComponent, "getAccessibleContext", "()Ljavax/accessibility/AccessibleContext;") => Self::Accessible("TEXT"),
        (Checkbox, "getAccessibleContext", "()Ljavax/accessibility/AccessibleContext;") => Self::Accessible("CHECK_BOX"),
        (Label, "getAccessibleContext", "()Ljavax/accessibility/AccessibleContext;") => Self::Accessible("LABEL"),
        (Container | Component | BorderLayout | CardLayout, "<init>", "()V") => Self::Empty,
        (FlowLayout, "<init>", "()V") => Self::Flow(0),
        (FlowLayout, "<init>", "(I)V") => Self::Flow(1),
        (FlowLayout, "<init>", "(III)V") => Self::Flow(3),
        (FlowLayout, "getAlignment", "()I") => Self::Get(layout::ALIGN),
        (FlowLayout, "setAlignment", "(I)V") => Self::Set(layout::ALIGN, 1),
        (GridLayout, "<init>", "()V") => Self::Grid(0),
        (GridLayout, "<init>", "(II)V") => Self::Grid(2),
        (GridLayout, "<init>", "(IIII)V") => Self::Grid(4),
        (GridLayout, "getRows", "()I") => Self::Get(layout::ROWS),
        (GridLayout, "getColumns", "()I") => Self::Get(layout::COLS),
        (GridLayout, "setRows", "(I)V") => Self::GridAxis(layout::ROWS),
        (GridLayout, "setColumns", "(I)V") => Self::GridAxis(layout::COLS),
        (GridBagLayout, "<init>", "()V") => Self::Empty,
        (GridBagConstraints, "<init>", "()V") => Self::Bag(bag::Operation::Init),
        (GridBagConstraints, "<init>", "(IIIIDDIILjava/awt/Insets;II)V") => Self::Set(0,11),
        (GridBagConstraints, "clone", "()Ljava/lang/Object;") => Self::Bag(bag::Operation::Clone),
        (GridBagLayout, "getConstraints", "(Ljava/awt/Component;)Ljava/awt/GridBagConstraints;") => Self::Bag(bag::Operation::Get),
        (GridBagLayout, "setConstraints", "(Ljava/awt/Component;Ljava/awt/GridBagConstraints;)V") => Self::Bag(bag::Operation::Set),
        (CardLayout, "next", "(Ljava/awt/Container;)V") => Self::Card(layout::Card::Next),
        (CardLayout, "previous", "(Ljava/awt/Container;)V") => Self::Card(layout::Card::Previous),
        (CardLayout, "first", "(Ljava/awt/Container;)V") => Self::Card(layout::Card::First),
        (CardLayout, "last", "(Ljava/awt/Container;)V") => Self::Card(layout::Card::Last),
        (CardLayout, "show", "(Ljava/awt/Container;Ljava/lang/String;)V") => Self::Card(layout::Card::Show),
        (BorderLayout | CardLayout, "<init>", "(II)V") => Self::Set(layout::HGAP, 2),
        (GridLayout | FlowLayout | BorderLayout | CardLayout, "getHgap", "()I") => Self::Get(layout::HGAP),
        (GridLayout | FlowLayout | BorderLayout | CardLayout, "getVgap", "()I") => Self::Get(layout::VGAP),
        (GridLayout | FlowLayout | BorderLayout | CardLayout, "setHgap", "(I)V") => Self::Set(layout::HGAP, 1),
        (GridLayout | FlowLayout | BorderLayout | CardLayout, "setVgap", "(I)V") => Self::Set(layout::VGAP, 1),
        (Frame, "setTitle", "(Ljava/lang/String;)V") => Self::Set(TEXT, 1),
        (Frame, "getTitle", STRING) => Self::Get(TEXT),
        (Label | TextComponent, "setText", "(Ljava/lang/String;)V") => Self::Set(TEXT, 1),
        (Label | TextComponent, "getText", STRING) => Self::Get(TEXT),
        (Button | Checkbox | MenuItem, "setLabel", "(Ljava/lang/String;)V") => Self::Set(TEXT, 1),
        (Button | Checkbox | MenuItem, "getLabel", STRING) => Self::Get(TEXT),
        (MenuComponent, "getParent", "()Ljava/awt/MenuContainer;") => Self::Get(PARENT),
        (MenuBar | Menu | MenuItem | CheckboxMenuItem | PopupMenu, "<init>", "()V") => Self::Init(false,false),
        (Menu | MenuItem | CheckboxMenuItem | PopupMenu, "<init>", "(Ljava/lang/String;)V") => Self::Init(false,true),
        (Menu, "<init>", "(Ljava/lang/String;Z)V") => Self::MenuOp(menu::Operation::TearOff),
        (Menu, "isTearOff", "()Z") => Self::Get(CHECKED),
        (MenuItem, "<init>", "(Ljava/lang/String;Ljava/awt/MenuShortcut;)V") => Self::MenuOp(menu::Operation::ShortcutInit),
        (MenuItem, "setShortcut", "(Ljava/awt/MenuShortcut;)V") => Self::MenuOp(menu::Operation::Shortcut),
        (MenuItem, "getShortcut", "()Ljava/awt/MenuShortcut;") => Self::Get(SHORTCUT),
        (MenuItem, "deleteShortcut", "()V") => Self::MenuOp(menu::Operation::DeleteShortcut),
        (MenuShortcut, "<init>", "(I)V") => Self::Set(0,1),
        (MenuShortcut, "<init>", "(IZ)V") => Self::Set(0,2),
        (MenuShortcut, "getKey", "()I") => Self::Get(0),
        (MenuShortcut, "usesShiftModifier", "()Z") => Self::Get(1),
        (Frame, "setMenuBar", "(Ljava/awt/MenuBar;)V") => Self::MenuOp(menu::Operation::Attach(BAR)),
        (Frame, "getMenuBar", "()Ljava/awt/MenuBar;") => Self::Get(BAR),
        (Component, "add", "(Ljava/awt/PopupMenu;)V") => Self::MenuOp(menu::Operation::Attach(POPUP)),
        (PopupMenu, "show", "(Ljava/awt/Component;II)V") => Self::MenuOp(menu::Operation::Show),
        (MenuBar, "add", "(Ljava/awt/Menu;)Ljava/awt/Menu;") => Self::MenuOp(menu::Operation::Append),
        (MenuBar, "getMenuCount" | "countMenus", "()I") => Self::Get(COUNT),
        (MenuBar, "getMenu", "(I)Ljava/awt/Menu;") => Self::MenuOp(menu::Operation::At),
        (Menu, "getItemCount" | "countItems", "()I") => Self::Get(COUNT),
        (Menu, "getItem", "(I)Ljava/awt/MenuItem;") => Self::MenuOp(menu::Operation::At),
        (Menu, "add", "(Ljava/awt/MenuItem;)Ljava/awt/MenuItem;") => Self::MenuOp(menu::Operation::Append),
        (Menu, "add", "(Ljava/lang/String;)V") => Self::MenuOp(menu::Operation::AddLabel),
        (Menu, "addSeparator", "()V") => Self::MenuOp(menu::Operation::Separator),
        (Menu | MenuBar, "remove", "(I)V") => Self::MenuOp(menu::Operation::RemoveIndex),
        (Menu | MenuBar, "remove", "(Ljava/awt/MenuComponent;)V") => Self::MenuOp(menu::Operation::Remove),
        (Menu, "removeAll", "()V") => Self::MenuOp(menu::Operation::Clear),
        (MenuBar, "getAccessibleContext", "()Ljavax/accessibility/AccessibleContext;") => Self::Accessible("MENU_BAR"),
        (Menu, "getAccessibleContext", "()Ljavax/accessibility/AccessibleContext;") => Self::Accessible("MENU"),
        (PopupMenu, "getAccessibleContext", "()Ljavax/accessibility/AccessibleContext;") => Self::Accessible("POPUP_MENU"),
        (MenuItem, "getAccessibleContext", "()Ljavax/accessibility/AccessibleContext;") => Self::Accessible("MENU_ITEM"),
        (CheckboxMenuItem, "getAccessibleContext", "()Ljavax/accessibility/AccessibleContext;") => Self::Accessible("CHECK_BOX"),
        (CheckboxMenuItem, "<init>", "(Ljava/lang/String;Z)V") => Self::CheckInit,
        (MenuItem, "isEnabled", "()Z") => Self::Flag(DISABLED,false),
        (MenuItem, "setEnabled", "(Z)V") => Self::Flag(DISABLED,true),
        (Choice | AwtList | CheckboxMenuItem | Checkbox, "addItemListener", "(Ljava/awt/event/ItemListener;)V") => Self::Listen(ITEMS),
        (ItemListener, "itemStateChanged", ITEM) => Self::Abstract,
        (ItemEvent, "getStateChange", "()I") => Self::Get(3),
        (ItemEvent, "getItem", "()Ljava/lang/Object;") => Self::Get(2),
        (ItemEvent, "getItemSelectable", "()Ljava/awt/ItemSelectable;") => Self::Get(0),
        (Button | MenuItem, "setActionCommand", "(Ljava/lang/String;)V") => Self::Set(COMMAND, 1),
        (Button | MenuItem, "getActionCommand", STRING) => Self::ActionCommand,
        (AwtList | Button | MenuItem, "addActionListener", "(Ljava/awt/event/ActionListener;)V") => Self::Listen(LISTENERS),
        (ActionListener, "actionPerformed", ACTION) => Self::Abstract,
        (AWTEvent, "getID", "()I") => Self::Get(1),
        (ActionEvent, "getActionCommand", STRING) => Self::Get(2),
        (Container, "add", "(Ljava/awt/Component;)Ljava/awt/Component;") => Self::Add,
        (Container, "add", "(Ljava/awt/Component;Ljava/lang/Object;)V") => Self::Constrained(false),
        (Container, "add", "(Ljava/lang/String;Ljava/awt/Component;)Ljava/awt/Component;") => Self::Constrained(true),
        (Container, "getComponentCount", "()I") => Self::Get(COUNT),
        (Container, "getLayout", "()Ljava/awt/LayoutManager;") => Self::Get(LAYOUT),
        (Container, "setLayout", "(Ljava/awt/LayoutManager;)V") => Self::Set(LAYOUT, 1),
        (Component, "setSize", "(II)V") => Self::Set(WIDTH, 2),
        (Component, "setSize", "(Ljava/awt/Dimension;)V") => Self::DimensionArg,
        (Component, "getSize", "()Ljava/awt/Dimension;") => Self::Geometry(Geo::Copy(WIDTH,false)),
        (Component, "getSize", "(Ljava/awt/Dimension;)Ljava/awt/Dimension;") => Self::Geometry(Geo::Copy(WIDTH,true)),
        (Component, "getLocation", "()Ljava/awt/Point;") => Self::Geometry(Geo::Copy(X,false)),
        (Component, "getLocation", "(Ljava/awt/Point;)Ljava/awt/Point;") => Self::Geometry(Geo::Copy(X,true)),
        (Component, "getBounds", "()Ljava/awt/Rectangle;") => Self::Geometry(Geo::Copy(0,false)),
        (Component, "getBounds", "(Ljava/awt/Rectangle;)Ljava/awt/Rectangle;") => Self::Geometry(Geo::Copy(0,true)),
        (Component, "contains" | "inside", "(II)Z") => Self::Geometry(Geo::Contains(false)),
        (Component, "contains", "(Ljava/awt/Point;)Z") => Self::Geometry(Geo::Contains(true)),
        (Component, "getComponentAt" | "locate", "(II)Ljava/awt/Component;") => Self::Geometry(Geo::Hit(false,false)),
        (Component, "getComponentAt", "(Ljava/awt/Point;)Ljava/awt/Component;") => Self::Geometry(Geo::Hit(false,true)),
        (Container, "findComponentAt", "(II)Ljava/awt/Component;") => Self::Geometry(Geo::Hit(true,false)),
        (Container, "findComponentAt", "(Ljava/awt/Point;)Ljava/awt/Component;") => Self::Geometry(Geo::Hit(true,true)),
        (Component, "getPreferredSize", "()Ljava/awt/Dimension;") => Self::Geometry(Geo::Size(PREFERRED)),
        (Component, "getMinimumSize", "()Ljava/awt/Dimension;") => Self::Geometry(Geo::Size(MINIMUM)),
        (Component, "setPreferredSize", "(Ljava/awt/Dimension;)V") => Self::Set(PREFERRED,1),
        (Component, "setMinimumSize", "(Ljava/awt/Dimension;)V") => Self::Set(MINIMUM,1),
        (Component, "getBaseline", "(II)I") => Self::Constant(-1),
        (Component, "applyComponentOrientation", "(Ljava/awt/ComponentOrientation;)V") => Self::Geometry(Geo::Apply),
        (Component, "setComponentOrientation", "(Ljava/awt/ComponentOrientation;)V") => Self::Set(ORIENTATION,1),
        (Component, "getComponentOrientation", "()Ljava/awt/ComponentOrientation;") => Self::Geometry(Geo::Orientation),
        (ComponentOrientation, "isLeftToRight", "()Z") => Self::Get(0),
        (ComponentOrientation, "isHorizontal", "()Z") => Self::Constant(1),
        (GridBagLayout, "getLayoutOrigin", "()Ljava/awt/Point;") => Self::Measure(measurement::Query::Origin),
        (GridBagLayout, "getLayoutDimensions", "()[[I") => Self::Measure(measurement::Query::Axes(false)),
        (GridBagLayout, "getLayoutWeights", "()[[D") => Self::Measure(measurement::Query::Axes(true)),
        (GridBagLayout, "location", "(II)Ljava/awt/Point;") => Self::Measure(measurement::Query::Location),
        (Component, "setBounds", "(IIII)V") => Self::Set(X, 4),
        (Component, "setLocation", "(II)V") => Self::Set(X, 2),
        (Component, "getX", "()I") => Self::Geometry(Geo::Axis(X)),
        (Component, "getY", "()I") => Self::Geometry(Geo::Axis(Y)),
        (Component, "getWidth", "()I") => Self::Geometry(Geo::Axis(WIDTH)),
        (Component, "getHeight", "()I") => Self::Geometry(Geo::Axis(HEIGHT)),
        (Component, "getParent", "()Ljava/awt/Container;") => Self::Get(PARENT),
        (Component, "setVisible", "(Z)V") => Self::Flag(HIDDEN, true),
        (Component, "isVisible", "()Z") => Self::Flag(HIDDEN, false),
        (Component, "setEnabled", "(Z)V") => Self::Flag(DISABLED, true),
        (Component, "isEnabled", "()Z") => Self::Flag(DISABLED, false),
        (Dialog, "<init>", "(Ljava/awt/Frame;)V") => Self::WindowOp(window::Operation::Init(false,false)),
        (Dialog, "<init>", "(Ljava/awt/Frame;Z)V") => Self::WindowOp(window::Operation::Init(false,true)),
        (Dialog, "<init>", "(Ljava/awt/Frame;Ljava/lang/String;)V" | "(Ljava/awt/Dialog;Ljava/lang/String;)V") => Self::WindowOp(window::Operation::Init(true,false)),
        (Dialog, "<init>", "(Ljava/awt/Frame;Ljava/lang/String;Z)V" | "(Ljava/awt/Dialog;Ljava/lang/String;Z)V") => Self::WindowOp(window::Operation::Init(true,true)),
        (Dialog, "getTitle", STRING) => Self::Get(TEXT),
        (Dialog, "setTitle", "(Ljava/lang/String;)V") => Self::Set(TEXT,1),
        (Dialog, "isModal", "()Z") => Self::Get(CHECKED),
        (Dialog, "setModal", "(Z)V") => Self::Set(CHECKED,1),
        (Dialog, "getAccessibleContext", "()Ljavax/accessibility/AccessibleContext;") => Self::Accessible("DIALOG"),
        (Window, "getOwner", "()Ljava/awt/Window;") => Self::Get(window::OWNER),
        (Window, "pack", "()V") => Self::WindowOp(window::Operation::Pack),
        (Window, "setVisible", "(Z)V") => Self::WindowOp(window::Operation::Visible),
        (Window, "dispose", "()V") => Self::WindowOp(window::Operation::Dispose),
        (Frame | Dialog, "isResizable", "()Z") => Self::Flag(window::FIXED,false),
        (Frame | Dialog, "setResizable", "(Z)V") => Self::Flag(window::FIXED,true),
        (Window, "addWindowListener", "(Ljava/awt/event/WindowListener;)V") => Self::Listen(window::LISTENERS),
        (WindowAdapter, "<init>", "()V") => Self::Empty,
        (WindowListener, "windowOpened" | "windowClosing" | "windowClosed" | "windowIconified" | "windowDeiconified" | "windowActivated" | "windowDeactivated", WINDOW_EVENT) => Self::Abstract,
        (WindowAdapter, "windowOpened" | "windowClosing" | "windowClosed" | "windowIconified" | "windowDeiconified" | "windowActivated" | "windowDeactivated", WINDOW_EVENT) => Self::Empty,
        (WindowEvent, "getWindow", "()Ljava/awt/Window;") => Self::Get(0),
        (ComponentEvent, "getComponent", "()Ljava/awt/Component;") => Self::Get(0),
    }

    pub(super) fn access(self) -> u16 {
        if matches!(self, Self::Later | Self::DispatchThread) {
            PUBLIC | STATIC
        } else if matches!(self, Self::Abstract) {
            PUBLIC | ABSTRACT
        } else {
            PUBLIC
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let component = class;
        match self {
            Self::Repaint(arg, timed) => canvas::repaint(arg, timed, l, c),
            Self::Units => {
                field(class, 6, 0, c);
                field(class, 7, 0, c);
                c.push(W::I32Mul);
            }
            Self::MousePoint => {
                field(class, 3, 0, c);
                field(class, 4, 0, c);
                c.push(W::StructNew(l.builtin_instance(point::OWNER)));
            }
            Self::Synchronize => {
                if let Some(d) = l.browser {
                    c.extend([
                        W::GlobalGet(d.measuring),
                        W::I32Eqz,
                        W::If(BlockType::Empty),
                        W::I32Const(1),
                        W::GlobalSet(d.measuring),
                        NIL,
                        W::I32Const(1),
                        W::Call(l.browser_loop()),
                        W::I32Const(0),
                        W::GlobalSet(d.measuring),
                        W::End,
                    ]);
                }
            }
            Self::DispatchThread => c.push(
                l.browser
                    .map_or(W::I32Const(0), |d| W::GlobalGet(d.dispatching)),
            ),
            Self::Later => return display::later(l, c),
            Self::Control(op) => return op.emit(class, l, c),
            Self::Options(op) => return op.emit(class, l, c),
            Self::Empty => {}
            Self::Abstract => c.push(W::Unreachable),
            Self::TextInit(text) => {
                Self::Init(false, text).emit(class, l, c)?;
                let arg = if text { 2 } else { 1 };
                c.extend([
                    W::LocalGet(0),
                    cast(component),
                    W::LocalGet(arg),
                    W::I32Const(0),
                    W::LocalGet(arg),
                    W::I32Const(0),
                    W::I32GtS,
                    W::Select,
                    store(component, COLUMNS),
                ]);
            }
            Self::CheckInit => {
                Self::Init(false, true).emit(class, l, c)?;
                put(component, 0, CHECKED, W::LocalGet(2), c);
            }
            Self::Accessible(role) => {
                let context = Builtin::Beans(beans::Class::AccessibleWidget);
                let ty = l.builtin_instance(context);
                let ctor = beans::accessibility_constructor(class, context, "()V", l)?;
                field(component, CONTEXT, 0, c);
                c.extend([
                    W::RefIsNull,
                    W::If(BlockType::Empty),
                    W::StructNewDefault(ty),
                    W::LocalTee(1),
                    W::Call(ctor),
                ]);
                let roles = Builtin::Accessibility(
                    crate::wasm::bytecode::accessibility::Class::AccessibleRole,
                );
                let owner = l.classes.load_builtin(roles);
                c.push(W::Call(l.initialize(owner)));
                put(
                    ty,
                    1,
                    5,
                    W::GlobalGet(l.object_constant(roles, role).index),
                    c,
                );
                put(component, 0, CONTEXT, W::LocalGet(1), c);
                c.push(W::End);
                field(component, CONTEXT, 0, c);
                return Ok(vec![PAYLOAD]);
            }
            Self::Init(frame, text) => {
                c.extend([
                    W::Call(static_call(class, ENVIRONMENT, "isHeadless", "()Z", l)?),
                    W::If(BlockType::Empty),
                ]);
                c.extend(exceptions::throw_new(l.exception(HEADLESS)));
                c.push(W::End);
                put(
                    component,
                    0,
                    TEXT,
                    if text { W::LocalGet(1) } else { literal("", l) },
                    c,
                );
                if frame {
                    let border = l.builtin_instance(Builtin::Desktop(BorderLayout));
                    put(component, 0, LAYOUT, W::StructNewDefault(border), c);
                    put(component, 0, HIDDEN, W::I32Const(1), c);
                    if let Some(display) = l.browser {
                        put(component, 0, NEXT, W::GlobalGet(display.roots), c);
                        c.extend([W::LocalGet(0), W::GlobalSet(display.roots)]);
                    }
                }
            }
            Self::Get(index) => field(class, index, 0, c),
            Self::Set(index, count) => {
                if (index == X || index == WIDTH) && count >= 2 {
                    put(component, 0, MEASURED, NIL, c);
                }
                if index == X && count >= 2 {
                    put(component, 0, POSITIONED, W::I32Const(1), c);
                }
                for i in 0..count {
                    put(class, 0, index + i, W::LocalGet(i + 1), c);
                }
            }
            Self::Flag(index, write) => {
                if write {
                    c.extend([
                        W::LocalGet(0),
                        cast(component),
                        W::LocalGet(1),
                        W::I32Eqz,
                        store(component, index),
                    ]);
                } else {
                    field(component, index, 0, c);
                    c.push(W::I32Eqz);
                }
            }
            Self::WindowOp(op) => return op.emit(class, l, c),
            Self::Flow(args) => layout::flow(class, args, c),
            Self::Grid(args) => layout::grid(class, args, l, c),
            Self::Bag(op) => return op.emit(l, c),
            Self::Card(op) => return op.emit(l, c),
            Self::GridAxis(axis) => layout::axis(class, axis, l, c),
            Self::Constant(value) => c.push(W::I32Const(value)),
            Self::Geometry(op) => return op.emit(l, c),
            Self::Scroll(op) => return op.emit(l, c),
            Self::Measure(op) => return op.emit(l, c),
            Self::DimensionArg => {
                put(component, 0, MEASURED, NIL, c);
                null_check(l, c);
                let dim = l.classes.load_builtin(point::DIMENSION);
                for index in 0..2 {
                    c.extend([W::LocalGet(0), cast(component)]);
                    field(dim, index, 1, c);
                    c.push(store(component, WIDTH + index));
                }
            }
            Self::ActionCommand => command(component, 0, c),
            Self::Add | Self::Constrained(_) => {
                let component = l.classes.load_builtin(COMPONENT);
                let scratch = if matches!(self, Self::Add) { 2 } else { 3 };
                if matches!(self, Self::Constrained(true)) {
                    // Normalize add(String, Component) to the component-first order.
                    c.extend([
                        W::LocalGet(1),
                        W::LocalGet(2),
                        W::LocalSet(1),
                        W::LocalSet(2),
                    ]);
                }
                null_check(l, c);
                // Reject cycles before mutating either end of the child list.
                c.extend([
                    W::LocalGet(0),
                    W::LocalSet(scratch),
                    W::Loop(BlockType::Empty),
                    W::LocalGet(scratch),
                    W::LocalGet(1),
                    W::RefEq,
                    W::If(BlockType::Empty),
                ]);
                c.extend(exceptions::throw_new(
                    l.exception(Builtin::IllegalArgumentException),
                ));
                c.push(W::End);
                field(component, PARENT, scratch, c);
                c.extend([
                    W::LocalTee(scratch),
                    W::RefIsNull,
                    W::I32Eqz,
                    W::BrIf(0),
                    W::End,
                ]);
                field(component, PARENT, 1, c);
                c.extend([
                    W::RefIsNull,
                    W::I32Eqz,
                    W::LocalGet(1),
                    W::RefTestNonNull(HeapType::Concrete(
                        l.classes.load_builtin(Builtin::Desktop(Window)),
                    )),
                    W::I32Or,
                    W::If(BlockType::Empty),
                ]);
                c.extend(exceptions::throw_new(
                    l.exception(Builtin::IllegalArgumentException),
                ));
                c.push(W::End);
                if matches!(self, Self::Constrained(_)) {
                    layout::constraint(component, scratch, l, c);
                    bag::add(component, l, c)?;
                }
                layout::add_card(component, matches!(self, Self::Constrained(_)), l, c);
                // A ScrollPane replaces its sole child when another is added.
                c.extend([
                    W::LocalGet(0),
                    W::RefTestNonNull(HeapType::Concrete(
                        l.classes.load_builtin(Builtin::Desktop(ScrollPane)),
                    )),
                    W::If(BlockType::Empty),
                ]);
                field(component, FIRST, 0, c);
                c.extend([
                    W::LocalTee(scratch),
                    W::RefIsNull,
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                ]);
                put(component, scratch, PARENT, NIL, c);
                put(component, 0, LAST, NIL, c);
                put(component, 0, COUNT, W::I32Const(0), c);
                c.extend([W::End, W::End]);
                put(component, 1, PARENT, W::LocalGet(0), c);
                field(component, LAST, 0, c);
                c.extend([W::LocalTee(scratch), W::RefIsNull, W::If(BlockType::Empty)]);
                put(component, 0, FIRST, W::LocalGet(1), c);
                c.push(W::Else);
                put(component, scratch, NEXT, W::LocalGet(1), c);
                c.push(W::End);
                put(component, 0, LAST, W::LocalGet(1), c);
                c.extend([W::LocalGet(0), cast(component)]);
                field(component, COUNT, 0, c);
                c.extend([W::I32Const(1), W::I32Add, store(component, COUNT)]);
                if !matches!(self, Self::Constrained(false)) {
                    c.push(W::LocalGet(1));
                }
                return Ok(vec![PAYLOAD]);
            }
            Self::MenuOp(op) => return op.emit(class, l, c),
            Self::Listen(slot) => {
                let link = l.builtin_instance(LINK);
                c.extend([
                    W::LocalGet(1),
                    W::RefIsNull,
                    W::If(BlockType::Empty),
                    W::Return,
                    W::End,
                    W::LocalGet(1),
                    NIL,
                    W::StructNew(link),
                    W::LocalSet(2),
                ]);
                field(component, slot, 0, c);
                c.extend([W::LocalTee(3), W::RefIsNull, W::If(BlockType::Empty)]);
                put(component, 0, slot, W::LocalGet(2), c);
                c.extend([
                    W::Else,
                    W::Block(BlockType::Empty),
                    W::Loop(BlockType::Empty),
                ]);
                field(link, 1, 3, c);
                c.extend([W::RefIsNull, W::BrIf(1)]);
                field(link, 1, 3, c);
                c.extend([W::LocalSet(3), W::Br(0), W::End, W::End]);
                put(link, 3, 1, W::LocalGet(2), c);
                c.push(W::End);
                return Ok(vec![PAYLOAD; 2]);
            }
        }
        Ok(Vec::new())
    }
}

fn null_check<R: Read + Seek>(l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    c.extend([W::LocalGet(1), W::RefIsNull, W::If(BlockType::Empty)]);
    c.extend(exceptions::throw_new(
        l.exception(Builtin::NullPointerException),
    ));
    c.push(W::End);
}

fn command(class: u32, node: u32, c: &mut Vec<W<'static>>) {
    field(class, TEXT, node, c);
    field(class, COMMAND, node, c);
    field(class, COMMAND, node, c);
    c.extend([W::RefIsNull, W::TypedSelect(PAYLOAD)]);
}

fn store(class: u32, index: u32) -> W<'static> {
    W::StructSet {
        struct_type_index: class,
        field_index: index,
    }
}

fn put(class: u32, local: u32, index: u32, value: W<'static>, c: &mut Vec<W<'static>>) {
    c.extend([W::LocalGet(local), cast(class), value, store(class, index)]);
}
