import java.awt.*;
import java.awt.event.*;
import java.util.EventListener;
import java.io.*;

public class AwtInputEventsProbe {
    static class Manager extends DefaultKeyboardFocusManager {
        void checkSnapshots() {
            if (getKeyEventDispatchers() == null) {
                System.out.println("initial " + (getKeyEventPostProcessors() == null));
                return;
            }
            getKeyEventDispatchers().clear();
            getKeyEventPostProcessors().clear();
            System.out.println("handlers " + getKeyEventDispatchers().size() + " "
                    + getKeyEventPostProcessors().size());
        }

        public boolean postProcessKeyEvent(KeyEvent e) {
            System.out.println("manager " + e.isConsumed());
            return super.postProcessKeyEvent(e);
        }

        public void focusNextComponent(Component c) { System.out.println("forward"); }
    }

    static KeyEvent press(Canvas c, int code) {
        return new KeyEvent(c, KeyEvent.KEY_PRESSED, 1, 0, code, KeyEvent.CHAR_UNDEFINED);
    }

    static void dispatchKeys() {
        Manager manager = new Manager();
        KeyboardFocusManager old = KeyboardFocusManager.getCurrentKeyboardFocusManager();
        KeyboardFocusManager.setCurrentKeyboardFocusManager(manager);
        Canvas c = new Canvas();
        c.addKeyListener(new KeyAdapter() {
            public void keyPressed(KeyEvent e) {
                System.out.println("listener " + e.getKeyCode() + " " + e.isActionKey());
            }
        });
        manager.addKeyEventDispatcher(null);
        manager.addKeyEventPostProcessor(null);
        manager.checkSnapshots();
        KeyEventDispatcher second = e -> {
            System.out.println("second");
            return false;
        };
        KeyEventDispatcher first = e -> {
            System.out.println("first " + e.getKeyCode());
            manager.removeKeyEventDispatcher(second);
            if (e.getKeyCode() == KeyEvent.VK_B) e.consume();
            return e.getKeyCode() == KeyEvent.VK_C;
        };
        KeyEventPostProcessor after = e -> {
            System.out.println("after " + e.isConsumed());
            return e.getKeyCode() == KeyEvent.VK_D;
        };
        manager.addKeyEventDispatcher(first);
        manager.addKeyEventDispatcher(second);
        manager.addKeyEventDispatcher(second);
        manager.addKeyEventPostProcessor(after);
        manager.addKeyEventPostProcessor(after);
        manager.removeKeyEventPostProcessor(after);
        manager.checkSnapshots();
        c.dispatchEvent(press(c, KeyEvent.VK_F1));
        c.setFocusable(true);
        c.addNotify();
        try {
            for (int k : new int[]{KeyEvent.VK_A, KeyEvent.VK_B, KeyEvent.VK_C, KeyEvent.VK_D,
                    KeyEvent.VK_TAB, KeyEvent.VK_F24}) c.dispatchEvent(press(c, k));
            KeyEvent typed = new KeyEvent(c, KeyEvent.KEY_TYPED, 2, 0, 0, '\t');
            manager.processKeyEvent(c, press(c, KeyEvent.VK_TAB));
            manager.processKeyEvent(c, typed);
            System.out.println("typed " + typed.isConsumed());
            manager.redispatchEvent(c, press(c, KeyEvent.VK_HOME));
            KeyEventDispatcher direct = manager;
            System.out.println(direct.dispatchKeyEvent(press(c, KeyEvent.VK_ESCAPE)));
            manager.removeKeyEventDispatcher(first);
            manager.removeKeyEventPostProcessor(after);
            manager.checkSnapshots();
        } finally {
            c.removeNotify();
            KeyboardFocusManager.setCurrentKeyboardFocusManager(old);
        }
    }

    static class Source implements Adjustable, ItemSelectable {
        public int getOrientation() { return HORIZONTAL; }
        public int getMinimum() { return 0; }
        public int getMaximum() { return 100; }
        public int getVisibleAmount() { return 5; }
        public int getUnitIncrement() { return 1; }
        public int getBlockIncrement() { return 10; }
        public int getValue() { return 0; }
        public void setMinimum(int v) {}
        public void setMaximum(int v) {}
        public void setVisibleAmount(int v) {}
        public void setUnitIncrement(int v) {}
        public void setBlockIncrement(int v) {}
        public void setValue(int v) {}
        public void addAdjustmentListener(AdjustmentListener l) {}
        public void removeAdjustmentListener(AdjustmentListener l) {}
        public Object[] getSelectedObjects() { return null; }
        public void addItemListener(ItemListener l) {}
        public void removeItemListener(ItemListener l) {}
    }
    static void wheel(MouseWheelEvent event) {
        System.out.println(event.getX() + " " + event.getY() + " " + event.getXOnScreen()
                + " " + event.getYOnScreen() + " " + event.getScrollType() + " "
                + event.getScrollAmount() + " " + event.getWheelRotation() + " "
                + event.getPreciseWheelRotation() + " " + event.getUnitsToScroll() + " "
                + event.getClickCount() + " " + event.isPopupTrigger() + " " + event.getButton());
    }
    static class Counter implements ActionListener, Serializable {
        private static final long serialVersionUID = 1;
        final int value;
        static int calls;
        Counter(int n) { value = n; }
        public void actionPerformed(ActionEvent e) { calls += value; }
    }
    static class Pair extends AWTEventMulticaster {
        Pair(EventListener left, EventListener right) { super(left, right); }
        boolean same(EventListener left, EventListener right) { return a == left && b == right; }
        void write(ObjectOutputStream out) throws IOException { save(out, "action", this); }
    }
    static void multicaster() throws Exception {
        ActionListener first = e -> System.out.print("A");
        ActionListener second = e -> System.out.print("B");
        ActionListener both = AWTEventMulticaster.add(first, second);
        ActionListener three = AWTEventMulticaster.add(both, first);
        ActionEvent event = new ActionEvent(new Canvas(), 1001, "test");
        three.actionPerformed(event);
        AWTEventMulticaster.remove(three, first).actionPerformed(event);
        AWTEventMulticaster.remove(three, second).actionPerformed(event);
        both.actionPerformed(event);
        System.out.println();
        System.out.println((AWTEventMulticaster.remove(three, first) == both)
                + " " + (AWTEventMulticaster.remove(three, new Counter(1)) == three)
                + " " + (AWTEventMulticaster.add(first, null) == first)
                + " " + (AWTEventMulticaster.remove(first, first) == null));
        ActionListener[] leaves = AWTEventMulticaster.getListeners(three, ActionListener.class);
        System.out.println(leaves.length + " " + (leaves[1] == second)
                + " " + (leaves.getClass() == ActionListener[].class)
                + " " + AWTEventMulticaster.getListeners(three, KeyListener.class).length);
        leaves[0] = null;
        System.out.println(AWTEventMulticaster.getListeners(three, EventListener.class)[0] == first);
        try { AWTEventMulticaster.getListeners(first, null); throw new AssertionError(); }
        catch (NullPointerException ex) { System.out.println(ex.getMessage()); }
        Counter saved = new Counter(42);
        Pair pair = new Pair(first, saved);
        System.out.println(pair.same(first, saved) + " "
                + (AWTEventMulticaster.getListeners(pair, Counter.class)[0] == saved));
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        ObjectOutputStream out = new ObjectOutputStream(bytes);
        pair.write(out);
        out.writeObject(null);
        out.close();
        ObjectInputStream in = new ObjectInputStream(new ByteArrayInputStream(bytes.toByteArray()));
        System.out.println(in.readObject() + " " + ((Counter) in.readObject()).value
                + " " + (in.readObject() == null));
        ActionListener many = null;
        for (int i = 1; i <= 256; i++) many = AWTEventMulticaster.add(many, new Counter(i));
        many.actionPerformed(event);
        Counter[] order = AWTEventMulticaster.getListeners(many, Counter.class);
        System.out.println(order.length + " " + order[100].value + " " + Counter.calls);
        Canvas child = new Canvas();
        Container parent = new Container();
        HierarchyEvent change = new HierarchyEvent(child, HierarchyEvent.HIERARCHY_CHANGED, child, parent,
                HierarchyEvent.PARENT_CHANGED | HierarchyEvent.SHOWING_CHANGED);
        HierarchyListener a = e -> System.out.print((e.getComponent() == child) + " " + e.getChangeFlags());
        HierarchyListener b = e -> System.out.println(" " + (e.getChanged() == child)
                + " " + (e.getChangedParent() == parent));
        AWTEventMulticaster.add(a, b).hierarchyChanged(change);
        HierarchyBoundsListener moved = new HierarchyBoundsAdapter() {
            public void ancestorMoved(HierarchyEvent e) { System.out.println(e.getID() + " " + e.getChangeFlags()); }
        };
        AWTEventMulticaster.add(moved, moved).ancestorMoved(
                new HierarchyEvent(child, HierarchyEvent.ANCESTOR_MOVED, parent, null));
        HierarchyListener listener = e -> System.out.println(e.getID() + " " + e.getChangeFlags()
                + " " + (e.getComponent() == child) + " " + (e.getChangedParent() == parent));
        child.addHierarchyListener(listener);
        child.addHierarchyBoundsListener(moved);
        child.dispatchEvent(change);
        parent.add(child);
        parent.setLocation(4, 8);
        parent.remove(child);
        child.removeHierarchyListener(listener);
        child.removeHierarchyBoundsListener(moved);
        System.out.println(child.getHierarchyListeners().length + child.getHierarchyBoundsListeners().length);
    }
    static class WrappedEvent extends AWTEvent {
        WrappedEvent(Event e) { super(e); }
    }
    static class OldPanel extends Container {
        boolean accept;
        public boolean mouseDown(Event e, int x, int y) {
            System.out.println("down " + x + " " + y + " " + e.clickCount + " " + e.when + " " + e.modifiers);
            return accept;
        }
        public boolean keyDown(Event e, int key) {
            System.out.println("key " + key + " " + e.shiftDown());
            return true;
        }
        public boolean action(Event e, Object what) {
            System.out.println("action " + what);
            return true;
        }
    }
    static void legacy() {
        Event event = new Event("target", 88L, Event.MOUSE_DOWN, 3, 5, 9,
                Event.SHIFT_MASK | Event.CTRL_MASK | Event.META_MASK, "argument");
        event.translate(2, -1);
        event.clickCount = 2;
        event.evt = new Event(null, Event.ACTION_EVENT, "nested");
        System.out.println(event.toString());
        System.out.println(event.evt.toString());
        WrappedEvent copy = new WrappedEvent(event);
        System.out.println(copy.getID() + " " + copy.getSource());
        OldPanel root = new OldPanel();
        root.setLayout(null);
        root.setSize(300, 240);
        OldPanel leaf = new OldPanel();
        leaf.setBounds(20, 30, 80, 50);
        root.add(leaf);
        System.out.println(leaf.postEvent(event) + " " + event.x + " " + event.y);
        root.accept = true;
        System.out.println(leaf.postEvent(event) + " " + event.x + " " + event.y);
        leaf.accept = true;
        root.deliverEvent(event);
        System.out.println(event.x + " " + event.y);
        leaf.postEvent(new Event(leaf, 44L, Event.KEY_ACTION, 0, 0, Event.F2, Event.SHIFT_MASK));
        leaf.postEvent(new Event(leaf, Event.ACTION_EVENT, "direct"));
        MouseEvent mouse = new MouseEvent(leaf, MouseEvent.MOUSE_PRESSED, 987,
                InputEvent.BUTTON1_DOWN_MASK | InputEvent.SHIFT_DOWN_MASK, 10, 6, 2, false, 1);
        leaf.dispatchEvent(mouse);
        System.out.println(mouse.isConsumed());
        MouseAdapter adapter = new MouseAdapter() {};
        leaf.addMouseListener(adapter);
        leaf.removeMouseListener(adapter);
        leaf.dispatchEvent(mouse);
    }
    static class CustomEvent extends AWTEvent {
        CustomEvent(Object source) { super(source, RESERVED_ID_MAX + 1); }
    }

    static class EventTarget extends Container {
        protected void processEvent(AWTEvent e) {
            System.out.println("process " + e.getID() + " " + (e.getSource() == this));
            super.processEvent(e);
        }
        protected void processMouseEvent(MouseEvent e) {
            System.out.println("mouse " + e.getX());
            if (e.getX() > 0) super.processMouseEvent(e);
        }
        protected void processMouseMotionEvent(MouseEvent e) {
            System.out.println("motion " + e.getY());
        }
        protected void processComponentEvent(ComponentEvent e) {
            System.out.println("component " + e.getID());
        }
        protected void processHierarchyEvent(HierarchyEvent e) {
            System.out.println("change " + e.getChangeFlags());
        }
        protected void processContainerEvent(ContainerEvent e) {
            System.out.println("child " + (e.getChild().getParent() == this));
            super.processContainerEvent(e);
        }
        void probe() {
            MouseEvent click = new MouseEvent(this, MouseEvent.MOUSE_CLICKED, 7, 0, 4, 2, 1, false);
            MouseEvent move = new MouseEvent(this, MouseEvent.MOUSE_MOVED, 7, 0, 3, 6, 0, false);
            enableEvents(AWTEvent.MOUSE_MOTION_EVENT_MASK | AWTEvent.CONTAINER_EVENT_MASK);
            dispatchEvent(click);
            dispatchEvent(move);
            enableEvents(AWTEvent.MOUSE_EVENT_MASK | AWTEvent.COMPONENT_EVENT_MASK);
            disableEvents(AWTEvent.MOUSE_MOTION_EVENT_MASK);
            dispatchEvent(click);
            dispatchEvent(move);
            dispatchEvent(new ComponentEvent(this, ComponentEvent.COMPONENT_MOVED));
            disableEvents(AWTEvent.MOUSE_EVENT_MASK);
            dispatchEvent(click);
            addMouseListener(new MouseAdapter() {
                public void mouseClicked(MouseEvent e) { System.out.println("listener"); }
            });
            dispatchEvent(click);
            click.translatePoint(-4, 0);
            dispatchEvent(click);
            Canvas child = new Canvas();
            add(child);
            remove(child);
            enableEvents(AWTEvent.HIERARCHY_EVENT_MASK);
            Container parent = new Container();
            parent.add(this);
            parent.remove(this);
            CustomEvent event = new CustomEvent(parent);
            event.setSource(this);
            dispatchEvent(event);
        }
    }

    private static void peerLifecycle() {
        Container root = new Container();
        Panel panel = new Panel();
        Canvas child = new Canvas();
        HierarchyListener listener = e -> {
            Component source = e.getComponent();
            System.out.println((source == root ? "R" : source == panel ? "P" : "C")
                    + (e.getChanged() == root ? "R" : e.getChanged() == panel ? "P" : "C")
                    + (e.getChangedParent() == root ? "R" : e.getChangedParent() == panel ? "P" : "-")
                    + " " + e.getChangeFlags() + " " + source.isDisplayable() + " " + source.isShowing());
        };
        root.addHierarchyListener(listener);
        panel.addHierarchyListener(listener);
        child.addHierarchyListener(listener);
        System.out.println(child.getListeners(HierarchyListener.class)[0] == listener);
        System.out.println(child.getListeners(ActionListener.class).length);
        System.out.println(child.getListeners(java.util.EventListener.class).length);
        System.out.println(root.isLightweight());
        panel.add(child);
        root.add(panel);
        root.addNotify();
        System.out.println(root.isLightweight() + " " + panel.isLightweight() + " " + child.isLightweight());
        root.addNotify();
        panel.setVisible(false);
        child.setVisible(false);
        panel.setVisible(true);
        child.setVisible(true);
        root.remove(panel);
        root.add(panel);
        root.removeNotify();
        root.removeNotify();
        child.addNotify();
        child.removeNotify();
        root.setVisible(false);
        root.addNotify();
        panel.setVisible(false);
        root.setVisible(true);
        root.removeNotify();
    }

    static void observers() {
        Toolkit tk = Toolkit.getDefaultToolkit();
        Panel panel = new Panel();
        long mouse = AWTEvent.MOUSE_EVENT_MASK;
        long motion = AWTEvent.MOUSE_MOTION_EVENT_MASK;
        long high = 1L << 61;
        AWTEventListener second = event -> System.out.println("second " + event.getID());
        AWTEventListener first = event -> {
            System.out.println("first " + event.getID());
            if (event.getID() == MouseEvent.MOUSE_PRESSED) tk.removeAWTEventListener(second);
        };
        AWTEventListenerProxy wrapped = new AWTEventListenerProxy(motion, first);
        tk.addAWTEventListener(null, mouse);
        tk.removeAWTEventListener(null);
        tk.addAWTEventListener(wrapped, mouse | high);
        tk.addAWTEventListener(second, mouse);
        tk.addAWTEventListener(first, mouse | motion);
        AWTEventListener[] all = tk.getAWTEventListeners();
        AWTEventListenerProxy proxy = (AWTEventListenerProxy) all[0];
        if (all.length != 2 || proxy.getListener() != first || proxy == wrapped
                || proxy.getEventMask() != (mouse | motion | high)
                || tk.getAWTEventListeners(mouse | motion).length != 1
                || tk.getAWTEventListeners(high).length != 1
                || tk.getAWTEventListeners(mouse).length != 2
                || tk.getAWTEventListeners(0).length != 2) throw new AssertionError("observer masks");
        all[0] = null;
        panel.addMouseListener(new MouseAdapter() {
            public void mousePressed(MouseEvent e) { System.out.println("local"); }
        });
        wrapped.eventDispatched(new ComponentEvent(panel, ComponentEvent.COMPONENT_MOVED));
        for (int id : new int[]{MouseEvent.MOUSE_MOVED, MouseEvent.MOUSE_PRESSED,
                MouseEvent.MOUSE_RELEASED, MouseEvent.MOUSE_DRAGGED})
            panel.dispatchEvent(new MouseEvent(panel, id, 1, 0, 2, 3, 1, false));
        tk.removeAWTEventListener(proxy);
        tk.removeAWTEventListener(first);
        tk.addAWTEventListener(second, AWTEvent.CONTAINER_EVENT_MASK);
        Panel child = new Panel();
        panel.add(child);
        panel.remove(child);
        tk.removeAWTEventListener(second);
        if (tk.getAWTEventListeners().length != 0) throw new AssertionError("remove observers");
    }

    static void modifiers() {
        try {
            Toolkit.getDefaultToolkit().areExtraMouseButtonsEnabled();
            throw new AssertionError();
        } catch (HeadlessException expected) {}
        Panel source = new Panel();
        KeyEvent key = new KeyEvent(source, KeyEvent.KEY_PRESSED, 1, 0, KeyEvent.VK_A, 'a');
        for (int mask : new int[]{0, 1, 4, 8, 16, 28, 63, 64, 128, 256, 512, 1024,
                2048, 4096, 8192, 0x3fc0, 0x3fff, 1 | InputEvent.CTRL_DOWN_MASK,
                InputEvent.BUTTON3_MASK | InputEvent.BUTTON1_DOWN_MASK,
                InputEvent.getMaskForButton(4), InputEvent.getMaskForButton(20),
                Integer.MIN_VALUE, -1}) {
            System.out.println("text " + mask + " [" + KeyEvent.getKeyModifiersText(mask)
                    + "][" + MouseEvent.getMouseModifiersText(mask)
                    + "][" + InputEvent.getModifiersExText(mask) + "]");
            key.setModifiers(mask);
            System.out.println("key " + key.getModifiers() + " " + key.getModifiersEx());
            for (int id : new int[]{MouseEvent.MOUSE_PRESSED, MouseEvent.MOUSE_RELEASED,
                    MouseEvent.MOUSE_CLICKED, MouseEvent.MOUSE_DRAGGED}) {
                for (int button = 0; button <= 3; button++) {
                    MouseEvent event = new MouseEvent(source, id, 1, mask, 0, 0, 0, false, button);
                    System.out.println(id + " " + button + " -> " + event.getButton()
                            + " " + event.getModifiers() + " " + event.getModifiersEx());
                }
            }
        }
    }

    static class Shortcut extends MenuShortcut {
        Shortcut(int code, boolean shift) { super(code, shift); }
        String parameters() { return paramString(); }
    }

    static void shortcuts() {
        for (int key : new int[]{KeyEvent.VK_S, KeyEvent.VK_8, KeyEvent.VK_F4, KeyEvent.VK_LEFT,
                KeyEvent.VK_NUMPAD2, KeyEvent.VK_ENTER, KeyEvent.VK_EURO_SIGN,
                KeyEvent.VK_UNDEFINED, 0x010003bb}) {
            for (boolean shift : new boolean[]{false, true}) {
                Shortcut value = new Shortcut(key, shift);
                MenuShortcut copy = new MenuShortcut(key, shift);
                if (!value.equals(copy) || !copy.equals((Object)value) || value.equals(null)
                        || value.equals("S") || value.equals(new MenuShortcut(key, !shift))
                        || value.equals(new MenuShortcut(key + 1, shift))) throw new AssertionError();
                System.out.println(KeyEvent.getKeyText(key) + " " + value.toString() + " "
                        + value.parameters() + " " + value.hashCode());
            }
        }
    }

    public static void main(String[] args) throws Exception {
        observers();
        modifiers();
        shortcuts();
        try {
            new MenuBar();
            throw new AssertionError();
        } catch (HeadlessException expected) {}
        try {
            new MenuItem("test");
            throw new AssertionError();
        } catch (HeadlessException expected) {}
        try {
            new CheckboxMenuItem("test", true);
            throw new AssertionError();
        } catch (HeadlessException expected) {}
        legacy();
        new EventTarget().probe();
        peerLifecycle();
        multicaster();
        Source source = new Source();
        AdjustmentEvent live = new AdjustmentEvent(source, 601, AdjustmentEvent.BLOCK_INCREMENT, 37, true);
        AdjustmentEvent done = new AdjustmentEvent(source, 601, AdjustmentEvent.TRACK, 21);
        System.out.println((live.getAdjustable() == source) + " " + live.getAdjustmentType()
                + " " + live.getValue() + " " + live.getValueIsAdjusting() + " " + done.getValueIsAdjusting());
        ItemEvent selected = new ItemEvent(source, 701, "test", ItemEvent.SELECTED);
        System.out.println((selected.getItemSelectable() == source) + " " + selected.getItem() + " " + selected.getStateChange());
        System.out.println(new TextEvent(source, 900).getID());
        try {
            new AdjustmentEvent(null, 601, AdjustmentEvent.TRACK, 0);
            throw new AssertionError();
        } catch (IllegalArgumentException expected) {}
        Canvas target = new Canvas();
        try { target.getLocationOnScreen(); throw new AssertionError(); }
        catch (IllegalComponentStateException e) { System.out.println(e.getMessage()); }
        System.out.println(target.getAccessibleContext().getAccessibleComponent().getLocationOnScreen() == null);
        MouseEvent detached = new MouseEvent(target, 500, 0, 0, 7, 8, 1, false);
        System.out.println(detached.getXOnScreen() + " " + detached.getYOnScreen());
        wheel(new MouseWheelEvent(target, 507, 1, 0, 7, 8, 1, false, 0, 3, -2));
        wheel(new MouseWheelEvent(target, 507, 2, 0, 7, 8, -25, 38, 2, true, 1, 4, 3));
        wheel(new MouseWheelEvent(target, 507, 3, 0, 7, 8, 25, -38, 0, false, 0, 5, -1, -1.75));
        MouseAdapter once = new MouseAdapter() {
            public void mouseClicked(MouseEvent e) {
                target.removeMouseListener(this);
                System.out.println("once");
            }
        };
        MouseAdapter always = new MouseAdapter() {
            public void mouseClicked(MouseEvent e) {
                System.out.println(e.getClickCount() + " " + e.getButton() + " " + e.getWhen());
            }
            public void mouseDragged(MouseEvent e) {
                System.out.println(e.getPoint().x + " " + e.getY());
            }
        };
        target.addMouseListener(once);
        target.addMouseListener(always);
        target.addMouseMotionListener(always);
        target.addMouseWheelListener(always);
        target.getMouseListeners()[0] = null;
        System.out.println(target.getMouseListeners()[0] == once);
        MouseEvent click = new MouseEvent(target, MouseEvent.MOUSE_CLICKED, 77,
                InputEvent.SHIFT_DOWN_MASK, 2, 3, 24, 32, 1, false, MouseEvent.BUTTON1);
        click.translatePoint(5, 7);
        System.out.println(click.getX() + " " + click.getY() + " " + click.getXOnScreen()
                + " " + click.getLocationOnScreen().y + " " + click.isShiftDown());
        target.dispatchEvent(click);
        target.dispatchEvent(click);
        target.dispatchEvent(new MouseEvent(target, MouseEvent.MOUSE_DRAGGED, 88, 0, 7, 8, 0, false));
        System.out.println(target.getMouseListeners().length);
        System.out.println(target.getMouseMotionListeners()[0] == always && target.getMouseWheelListeners()[0] == always);
        target.removeMouseMotionListener(always);
        target.removeMouseWheelListener(always);
        System.out.println(target.getMouseMotionListeners().length + target.getMouseWheelListeners().length);
        KeyAdapter key = new KeyAdapter() {};
        target.addKeyListener(key);
        System.out.println(target.getKeyListeners()[0] == key);
        target.removeKeyListener(key);
        System.out.println(target.getKeyListeners().length);
        KeyEvent press = new KeyEvent(target, KeyEvent.KEY_PRESSED, 99, InputEvent.CTRL_DOWN_MASK,
                KeyEvent.VK_A, 'a', KeyEvent.KEY_LOCATION_STANDARD);
        System.out.println(press.getKeyCode() + " " + press.getKeyChar() + " " + press.getKeyLocation()
                + " " + press.isControlDown() + " " + press.getModifiersEx());
        press.consume();
        System.out.println(press.isConsumed());
        for (int n = 1; n <= 5; n++) System.out.println(InputEvent.getMaskForButton(n));
        try {
            new KeyEvent(target, KeyEvent.KEY_TYPED, 0, 0, KeyEvent.VK_A, 'a');
        } catch (IllegalArgumentException expected) {
            System.out.println("invalid typed");
        }
        dispatchKeys();
    }
}
