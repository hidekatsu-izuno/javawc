// Compiled as part of the guest. Only UI descriptions and input cross the
// host boundary. Application callbacks and Graphics objects stay in WasmGC.
package javawc.browser;

import java.awt.Graphics;
import java.awt.image.BufferedImage;
import java.io.ByteArrayOutputStream;
import javax.imageio.ImageIO;
import javax.accessibility.*;

public final class View {
    private static native int exchange(char[] message, byte[] pixels, char[] event);
    private static Component[] nodes = new Component[32];
    private static int count, layoutSequence;
    private static Applet appletRoot;
    private static java.util.ArrayList<Frame> frames = new java.util.ArrayList<Frame>();
    private static Frame activeFrame;
    private static Component requestedFocus, focusOwner;
    private static PopupMenu popup;
    private static java.util.ArrayList<Dialog> dialogs = new java.util.ArrayList<Dialog>();
    private static boolean disconnected;

    public static void main(String[] args) throws Exception {
        boolean headless = java.awt.GraphicsEnvironment.isHeadless();
        Applet applet = null;
        /* launch */
        EventQueue.drain();
        if (headless) return;
        if (applet != null) {
            appletRoot = applet;
            applet.active = true;
            applet.init();
            applet.start();
            EventQueue.drain();
        }
        pump(null);
        if (!disconnected) send("ready");
        if (applet != null) {
            applet.active = false;
            applet.stop();
            applet.destroy();
        }
    }

    private static Dialog activeModal() {
        for (int i = dialogs.size() - 1; i >= 0; --i) {
            Dialog d = dialogs.get(i);
            if (d.modal) return d;
        }
        return null;
    }
    private static void activate(Frame next) {
        if (next == activeFrame) return;
        Frame previous = activeFrame;
        activeFrame = next;
        if (previous != null) previous.notifyWindow(206);
        if (next != null && activeFrame == next) next.notifyWindow(205);
    }
    private static void activateRemaining() {
        for (int i = frames.size() - 1; i >= 0; --i) {
            Frame f = frames.get(i);
            if (f.visible) { activate(f); return; }
        }
        activate(null);
    }
    private static int readInt(char[] data, int pos) {
        return data[pos] | (data[pos + 1] << 16);
    }
    private static void measureChildren(char[] data, int length) {
        for (int pos = 2; pos + 10 <= length; pos += 10) {
            int id = data[pos];
            if (id == 0 || id > count) continue;
            Component child = nodes[id];
            if (child.parent == null || child.parent.id != data[pos + 1]) continue;
            child.applyBounds(readInt(data, pos + 2), readInt(data, pos + 4),
                readInt(data, pos + 6), readInt(data, pos + 8));
        }
    }
    private static void pump(Dialog until) throws Exception {
        // Grid report header plus two axes of up to 4096 (int, double) pairs.
        char[] event = new char[9 + 2 * 4096 * 6];
        boolean refresh = false;
        while (!disconnected && (appletRoot != null || frames.size() > 0 || dialogs.size() > 0)
                && (until == null || until.visible)) {
            if (refresh) {
                send("refresh\t0");
                refresh = false;
            }
            if (appletRoot != null) appletRoot.render();
            for (int i = 0; i < frames.size(); i++) frames.get(i).render();
            for (int i = 0; i < dialogs.size(); i++) dialogs.get(i).render();
            if (popup != null) {
                if (popup.acceptsInput()) popup.render();
                else popup = null;
            }
            if (requestedFocus != null) {
                if (requestedFocus.isFocusable() && requestedFocus.acceptsInput()) send("focus\t" + requestedFocus.id);
                requestedFocus = null;
            }
            // Reserve the low bit for continuation batches and zero for legacy clients.
            layoutSequence = layoutSequence >= 65534 ? 2 : layoutSequence + 2;
            int sequence = layoutSequence;
            send("bounds\t" + sequence);
            exchange("ready".toCharArray(), null, null);
            int length = exchange(null, null, event);
            // Only listener callbacks need a new snapshot. Reports never acknowledge user input.
            while (length >= 9 && (event[1] == 11 || event[1] == 12)) {
                int id = event[0];
                if (event[1] == 12) {
                    // A later input may have changed the layout before this report arrived.
                    if (id <= 1 || (id & 65534) == sequence) measureChildren(event, length);
                    if ((id & 1) == 0 && EventQueue.hasTasks()) {
                        EventQueue.drain();
                        refresh = true;
                        break;
                    }
                } else if (id > 0 && id <= count && nodes[id] instanceof Container) {
                    LayoutManager layout = ((Container)nodes[id]).getLayout();
                    if (layout instanceof GridBagLayout) ((GridBagLayout)layout).measure(event);
                }
                length = exchange(null, null, event);
            }
            if (refresh) continue;
            if (length < 2) {
                disconnected = true;
                while (dialogs.size() > 0) {
                    Dialog d = dialogs.get(dialogs.size() - 1);
                    d.notifyWindow(201);
                    d.dispose();
                }
                while (frames.size() > 0) {
                    Frame window = frames.get(frames.size() - 1);
                    window.notifyWindow(201);
                    EventQueue.drain();
                    window.dispose();
                }
                break;
            }
            int index = event[0];
            if (index <= 0 || index > count) continue;
            Component node = nodes[index];
            if (node.acceptsInput()) {
                String value = new String(event, 2, length - 2);
                if (event[1] == 1 || event[1] == 3 || event[1] == 7 || event[1] == 9) popup = null;
                if (event[1] == 6) node.input(value);
                else if (event[1] != 9) node.handle(event[1], value);
                EventQueue.drain();
            }
        }
    }

    // Cooperatively dispatch tasks once the current guest callback returns.
    public static class EventQueue {
        private static java.util.ArrayList<Runnable> tasks = new java.util.ArrayList<Runnable>();
        private static boolean dispatching;
        public static void invokeLater(Runnable task) {
            if (task == null) throw new NullPointerException();
            tasks.add(task);
        }
        public static boolean isDispatchThread() { return dispatching; }
        static boolean hasTasks() { return tasks.size() > 0; }
        static void drain() {
            dispatching = true;
            while (tasks.size() > 0) {
                Runnable next = tasks.remove(0);
                next.run();
            }
        }
    }

    static void checkDisplay() {
        if (java.awt.GraphicsEnvironment.isHeadless()) throw new java.awt.HeadlessException();
    }
    public static abstract class Dimension2D implements Cloneable {
        public abstract double getWidth();
        public abstract double getHeight();
        public abstract void setSize(double w, double h);
        public void setSize(Dimension2D d) { setSize(d.getWidth(), d.getHeight()); }
        public Object clone() { return new Dimension((int)getWidth(), (int)getHeight()); }
    }
    public static class Dimension extends Dimension2D implements java.io.Serializable {
        public int width, height;
        public Dimension() {}
        public Dimension(int w, int h) { width = w; height = h; }
        public Dimension(Dimension d) { this(d.width, d.height); }
        public double getWidth() { return width; }
        public double getHeight() { return height; }
        public Dimension getSize() { return new Dimension(width, height); }
        public void setSize(int w, int h) { width = w; height = h; }
        public void setSize(double w, double h) { setSize((int)Math.ceil(w), (int)Math.ceil(h)); }
        public void setSize(Dimension d) { setSize(d.width, d.height); }
        public boolean equals(Object other) {
            if (!(other instanceof Dimension)) return false;
            Dimension d = (Dimension)other;
            return width == d.width && height == d.height;
        }
        public int hashCode() {
            int sum = width + height;
            return sum * (sum + 1) / 2 + width;
        }
        public String toString() { return "java.awt.Dimension[width=" + width + ",height=" + height + "]"; }
    }

    public interface ComponentListener extends java.util.EventListener {
        void componentResized(ComponentEvent e);
        void componentMoved(ComponentEvent e);
        void componentShown(ComponentEvent e);
        void componentHidden(ComponentEvent e);
    }
    public static abstract class ComponentAdapter implements ComponentListener {
        public void componentResized(ComponentEvent e) {}
        public void componentMoved(ComponentEvent e) {}
        public void componentShown(ComponentEvent e) {}
        public void componentHidden(ComponentEvent e) {}
    }
    private static class ComponentNotification implements Runnable {
        private Component source;
        private int id;
        ComponentNotification(Component c, int eventId) { source = c; id = eventId; }
        public void run() { source.dispatchEvent(new ComponentEvent(source, id)); }
    }
    public static class ComponentEvent extends AWTEvent {
        public ComponentEvent(Component c, int id) { super(c, id); }
        public Component getComponent() { return (Component)getSource(); }
    }
    public static class InputEvent extends ComponentEvent {
        private int modifiers;
        private long when;
        private boolean consumed;
        InputEvent(Component c, int id, long time, int mods) {
            super(c, id); modifiers = mods; when = time;
        }
        public int getModifiersEx() { return modifiers; }
        public long getWhen() { return when; }
        public boolean isShiftDown() { return (modifiers & 64) != 0; }
        public boolean isControlDown() { return (modifiers & 128) != 0; }
        public boolean isMetaDown() { return (modifiers & 256) != 0; }
        public boolean isAltDown() { return (modifiers & 512) != 0; }
        public void consume() { consumed = true; }
        public boolean isConsumed() { return consumed; }
    }
    public static class MouseEvent extends InputEvent {
        private int x, y, clicks, button;
        private boolean popup;
        public MouseEvent(Component c, int id, long time, int mods, int x, int y, int clicks, boolean popup, int button) {
            super(c, id, time, mods);
            this.x = x; this.y = y; this.clicks = clicks; this.popup = popup; this.button = button;
        }
        public int getX() { return x; }
        public int getY() { return y; }
        public java.awt.Point getPoint() { return new java.awt.Point(x, y); }
        public int getClickCount() { return clicks; }
        public int getButton() { return button; }
        public boolean isPopupTrigger() { return popup; }
        public void translatePoint(int dx, int dy) { x += dx; y += dy; }
    }
    public static class KeyEvent extends InputEvent {
        private int code;
        private char key;
        public KeyEvent(Component c, int id, long time, int mods, int code, char key) {
            super(c, id, time, mods); this.code = code; this.key = key;
        }
        public int getKeyCode() { return code; }
        public char getKeyChar() { return key; }
        public void setKeyCode(int v) { code = v; }
        public void setKeyChar(char v) { key = v; }
    }
    public static class FocusEvent extends ComponentEvent {
        private boolean temporary;
        private Component opposite;
        public FocusEvent(Component c, int id) { this(c, id, false, null); }
        public FocusEvent(Component c, int id, boolean temporary) { this(c, id, temporary, null); }
        public FocusEvent(Component c, int id, boolean temporary, Component opposite) {
            super(c, id);
            this.temporary = temporary;
            this.opposite = opposite;
        }
        public boolean isTemporary() { return temporary; }
        public Component getOppositeComponent() { return opposite; }
    }
    public static abstract class FocusTraversalPolicy {
        public abstract Component getComponentAfter(Container root, Component c);
        public abstract Component getComponentBefore(Container root, Component c);
        public abstract Component getFirstComponent(Container root);
        public abstract Component getLastComponent(Container root);
        public abstract Component getDefaultComponent(Container root);
        public Component getInitialComponent(Window window) {
            if (window == null) throw new IllegalArgumentException();
            return getDefaultComponent(window);
        }
    }
    public static class ContainerOrderFocusTraversalPolicy extends FocusTraversalPolicy {
        private boolean implicit = true;
        public void setImplicitDownCycleTraversal(boolean value) { implicit = value; }
        public boolean getImplicitDownCycleTraversal() { return implicit; }
        protected boolean accept(Component c) {
            return c.isFocusable() && c.acceptsInput() && c.tabStop();
        }
        private void collect(Container parent, java.util.ArrayList<Component> order) {
            for (int i = 0; i < parent.getComponentCount(); i++) {
                Component child = parent.getComponent(i);
                order.add(child);
                if (child instanceof Container && !((Container)child).isFocusCycleRoot())
                    collect((Container)child, order);
            }
        }
        private Component search(Container root, Component from, boolean forward) {
            if (root == null || (from != null && from != root && !root.isAncestorOf(from)))
                throw new IllegalArgumentException();
            java.util.ArrayList<Component> order = new java.util.ArrayList<Component>();
            collect(root, order);
            int n = order.size();
            int index = order.indexOf(from);
            if (index < 0) index = forward ? n - 1 : 0;
            for (int i = 0; i < n; i++) {
                index = (index + (forward ? 1 : n - 1)) % n;
                Component c = order.get(index);
                if (accept(c)) return c;
                if (implicit && c instanceof Container && ((Container)c).isFocusCycleRoot() && c.acceptsInput()) {
                    Container nested = (Container)c;
                    FocusTraversalPolicy policy = nested.getFocusTraversalPolicy();
                    Component entry = forward ? policy.getDefaultComponent(nested) : policy.getLastComponent(nested);
                    if (entry != null) return entry;
                }
            }
            return null;
        }
        public Component getComponentAfter(Container root, Component c) {
            if (c == null) throw new IllegalArgumentException();
            return search(root, c, true);
        }
        public Component getComponentBefore(Container root, Component c) {
            if (c == null) throw new IllegalArgumentException();
            return search(root, c, false);
        }
        public Component getFirstComponent(Container root) { return search(root, null, true); }
        public Component getLastComponent(Container root) { return search(root, null, false); }
        public Component getDefaultComponent(Container root) { return getFirstComponent(root); }
    }
    public static class DefaultFocusTraversalPolicy extends ContainerOrderFocusTraversalPolicy {}
    public static class KeyboardFocusManager {
        private FocusTraversalPolicy policy = new DefaultFocusTraversalPolicy();
        private boolean custom;
        public FocusTraversalPolicy getDefaultFocusTraversalPolicy() { return policy; }
        public void setDefaultFocusTraversalPolicy(FocusTraversalPolicy value) {
            if (value == null) throw new IllegalArgumentException();
            policy = value;
            custom = true;
        }
        public Container getCurrentFocusCycleRoot() {
            return focusOwner == null ? null : focusOwner.getFocusCycleRootAncestor();
        }
        public void focusNextComponent(Component c) { if (c != null) c.transferFocus(); }
        public void focusPreviousComponent(Component c) { if (c != null) c.transferFocusBackward(); }
        public void focusNextComponent() { focusNextComponent(focusOwner); }
        public void focusPreviousComponent() { focusPreviousComponent(focusOwner); }
        public void downFocusCycle(Container c) { if (c != null) c.transferFocusDownCycle(); }
        public void upFocusCycle(Component c) { if (c != null) c.transferFocusUpCycle(); }
        public void upFocusCycle() { upFocusCycle(focusOwner); }
        public void downFocusCycle() {
            if (focusOwner instanceof Container) downFocusCycle((Container)focusOwner);
        }
        private static KeyboardFocusManager current = new KeyboardFocusManager();
        public static KeyboardFocusManager getCurrentKeyboardFocusManager() { return current; }
        public Component getFocusOwner() { return focusOwner; }
        public Component getPermanentFocusOwner() { return focusOwner; }
        public Window getFocusedWindow() {
            Component c = focusOwner;
            while (c != null && !(c instanceof Window)) c = c.parent;
            return (Window)c;
        }
    }
    private static void changeFocus(Component next, Component opposite) {
        Component previous = focusOwner;
        if (previous == next) return;
        focusOwner = null;
        if (previous != null)
            previous.dispatchEvent(new FocusEvent(previous, 1005, false, next == null ? opposite : next));
        if (next != null && next.isFocusable() && next.acceptsInput()) {
            focusOwner = next;
            next.dispatchEvent(new FocusEvent(next, 1004, false, previous == null ? opposite : previous));
        }
    }
    public interface MouseListener extends java.util.EventListener {
        void mouseClicked(MouseEvent e);
        void mousePressed(MouseEvent e);
        void mouseReleased(MouseEvent e);
        void mouseEntered(MouseEvent e);
        void mouseExited(MouseEvent e);
    }
    public static class MouseAdapter implements MouseListener, MouseMotionListener {
        public void mouseClicked(MouseEvent e) {}
        public void mousePressed(MouseEvent e) {}
        public void mouseReleased(MouseEvent e) {}
        public void mouseEntered(MouseEvent e) {}
        public void mouseExited(MouseEvent e) {}
        public void mouseMoved(MouseEvent e) {}
        public void mouseDragged(MouseEvent e) {}
    }
    public interface MouseMotionListener extends java.util.EventListener {
        void mouseMoved(MouseEvent e);
        void mouseDragged(MouseEvent e);
    }
    public static class MouseMotionAdapter implements MouseMotionListener {
        public void mouseMoved(MouseEvent e) {}
        public void mouseDragged(MouseEvent e) {}
    }
    public interface KeyListener extends java.util.EventListener {
        void keyTyped(KeyEvent e);
        void keyPressed(KeyEvent e);
        void keyReleased(KeyEvent e);
    }
    public static class KeyAdapter implements KeyListener {
        public void keyTyped(KeyEvent e) {}
        public void keyPressed(KeyEvent e) {}
        public void keyReleased(KeyEvent e) {}
    }
    public interface FocusListener extends java.util.EventListener {
        void focusGained(FocusEvent e);
        void focusLost(FocusEvent e);
    }
    public static class FocusAdapter implements FocusListener {
        public void focusGained(FocusEvent e) {}
        public void focusLost(FocusEvent e) {}
    }
    public static final class ComponentOrientation implements java.io.Serializable {
        public static final ComponentOrientation LEFT_TO_RIGHT = new ComponentOrientation(true);
        public static final ComponentOrientation RIGHT_TO_LEFT = new ComponentOrientation(false);
        public static final ComponentOrientation UNKNOWN = new ComponentOrientation(true);
        private boolean leftToRight;
        private ComponentOrientation(boolean ltr) { leftToRight = ltr; }
        public boolean isHorizontal() { return true; }
        public boolean isLeftToRight() { return leftToRight; }
        public static ComponentOrientation getOrientation(java.util.Locale locale) {
            String language = locale.getLanguage();
            if (language.equals("ar") || language.equals("fa") || language.equals("he")
                    || language.equals("iw") || language.equals("ji") || language.equals("yi")
                    || language.equals("ur")) return RIGHT_TO_LEFT;
            return LEFT_TO_RIGHT;
        }
    }

    public static class Component implements Accessible, MenuContainer {
        private java.util.ArrayList<MouseListener> mouseListeners = new java.util.ArrayList<MouseListener>();
        public void addMouseListener(MouseListener l) { if (l != null) mouseListeners.add(l); }
        public void removeMouseListener(MouseListener l) { mouseListeners.remove(l); }
        private java.util.ArrayList<MouseMotionListener> mousemotionListeners = new java.util.ArrayList<MouseMotionListener>();
        public void addMouseMotionListener(MouseMotionListener l) { if (l != null) mousemotionListeners.add(l); }
        public void removeMouseMotionListener(MouseMotionListener l) { mousemotionListeners.remove(l); }
        private java.util.ArrayList<KeyListener> keyListeners = new java.util.ArrayList<KeyListener>();
        public void addKeyListener(KeyListener l) { if (l != null) keyListeners.add(l); }
        public void removeKeyListener(KeyListener l) { keyListeners.remove(l); }
        private java.util.ArrayList<FocusListener> focusListeners = new java.util.ArrayList<FocusListener>();
        public void addFocusListener(FocusListener l) { if (l != null) focusListeners.add(l); }
        public void removeFocusListener(FocusListener l) { focusListeners.remove(l); }

        public FocusListener[] getFocusListeners() {
            FocusListener[] result = new FocusListener[focusListeners.size()];
            for (int i = 0; i < result.length; i++) result[i] = focusListeners.get(i);
            return result;
        }
        private boolean focusable = true, trackFocus, explicitFocus;
        private boolean traversalKeys = true;
        public void setFocusTraversalKeysEnabled(boolean value) { traversalKeys = value; }
        public boolean getFocusTraversalKeysEnabled() { return traversalKeys; }
        public Container getFocusCycleRootAncestor() {
            Container root = parent;
            while (root != null && !root.isFocusCycleRoot()) root = root.parent;
            return root;
        }
        public boolean isFocusCycleRoot(Container root) { return getFocusCycleRootAncestor() == root; }
        private void transfer(boolean forward) {
            Container root = getFocusCycleRootAncestor();
            if (root == null) return;
            FocusTraversalPolicy policy = root.getFocusTraversalPolicy();
            Component next = forward ? policy.getComponentAfter(root, this) : policy.getComponentBefore(root, this);
            if (next != null && root.isAncestorOf(next)) next.requestFocusInWindow();
        }
        public void transferFocus() { transfer(true); }
        public void transferFocusBackward() { transfer(false); }
        public void nextFocus() { transferFocus(); }
        public void transferFocusUpCycle() {
            Container root = getFocusCycleRootAncestor();
            if (root instanceof Window) root.transferFocusDownCycle();
            else if (root != null) root.requestFocusInWindow();
        }
        private boolean nativeControl() {
            return this instanceof Button || this instanceof TextComponent || this instanceof Checkbox
                || this instanceof Choice || this instanceof List || this instanceof ScrollPane
                || this instanceof Scrollbar;
        }
        boolean tabStop() {
            return nativeControl() || explicitFocus || trackFocus || focusListeners.size() > 0 || keyListeners.size() > 0;
        }
        private int traversalMask() {
            if (!isFocusable() || !tabStop()) return 0;
            if (!traversalKeys) return 256;
            Container root = getFocusCycleRootAncestor();
            return root != null && root.customTraversal() ? 128 : 0;
        }
        public boolean isFocusable() { return focusable; }
        public boolean isFocusTraversable() { return isFocusable(); }
        public void setFocusable(boolean value) {
            explicitFocus = true;
            focusable = value;
            if (!value && focusOwner == this) changeFocus(null, null);
        }
        void releaseFocus() {
            Component c = focusOwner;
            while (c != null && c != this) c = c.parent;
            if (c != null) changeFocus(null, null);
        }
        public void requestFocus() { requestFocusInWindow(); }
        public boolean requestFocusInWindow() {
            if (!isFocusable() || !acceptsInput()) return false;
            trackFocus = true;
            requestedFocus = this;
            return true;
        }
        public boolean hasFocus() { return focusOwner == this; }
        public boolean isFocusOwner() { return focusOwner == this; }
        private int popupCount;
        private int inputMask() {
            return (mouseListeners.size() > 0 ? 1 : 0)
                + (mousemotionListeners.size() > 0 ? 2 : 0)
                + (keyListeners.size() > 0 ? 4 : 0)
                + (trackFocus || focusListeners.size() > 0 ? 8 : 0)
                + (popupCount > 0 ? 16 : 0)
                + (isFocusable() ? 0 : 32)
                + (nativeControl() || explicitFocus ? 64 : 0) + traversalMask();
        }
        // Fixed-width UTF-16 fields carry event ID, modifiers and input data.
        void input(String data) {
            if (data.length() < 1) return;
            int id = data.charAt(0);
            if (id == 9 && data.length() == 2 && focusOwner == this && traversalMask() == 128) {
                if (data.charAt(1) == 0) transferFocus();
                else transferFocusBackward();
            } else if ((id == 1004 || id == 1005) && (data.length() == 1 || data.length() == 3)) {
                int other = data.length() == 3 ? data.charAt(1) | (data.charAt(2) << 8) : 0;
                Component opposite = other > 0 && other <= count ? nodes[other] : null;
                if (id == 1004 && isFocusable()) changeFocus(this, opposite);
                if (id == 1005 && focusOwner == this) changeFocus(null, opposite);
            } else if (id >= 400 && id <= 402 && data.length() == 4) {
                dispatchEvent(new KeyEvent(this, id, System.currentTimeMillis(), data.charAt(1),
                    data.charAt(2), data.charAt(3)));
            } else if (id >= 500 && id <= 506 && data.length() == 6) {
                dispatchEvent(new MouseEvent(this, id, System.currentTimeMillis(), data.charAt(1),
                    data.charAt(2) - 16384, data.charAt(3) - 16384, data.charAt(4), id == 502 && data.charAt(5) == 3, data.charAt(5)));
            }
        }
        private java.util.ArrayList<ComponentListener> componentListeners;
        public void addComponentListener(ComponentListener l) {
            if (l == null) return;
            if (componentListeners == null) componentListeners = new java.util.ArrayList<ComponentListener>();
            componentListeners.add(l);
        }
        public void removeComponentListener(ComponentListener l) {
            if (componentListeners != null && l != null) componentListeners.remove(l);
        }
        public ComponentListener[] getComponentListeners() {
            int n = componentListeners == null ? 0 : componentListeners.size();
            ComponentListener[] result = new ComponentListener[n];
            for (int i = 0; i < n; i++) result[i] = componentListeners.get(i);
            return result;
        }
        private void postComponentEvent(int id) {
            if (componentListeners != null && componentListeners.size() > 0)
                EventQueue.invokeLater(new ComponentNotification(this, id));
        }
        protected void processComponentEvent(ComponentEvent e) {
            ComponentListener[] listeners = getComponentListeners();
            for (int i = 0; i < listeners.length; i++) {
                ComponentListener l = listeners[i];
                int id = e.getID();
                if (id == 100) l.componentMoved(e);
                if (id == 101) l.componentResized(e);
                if (id == 102) l.componentShown(e);
                if (id == 103) l.componentHidden(e);
            }
        }
        public void dispatchEvent(AWTEvent e) {
            int id = e.getID();
            if (id >= 100 && id <= 103 && e instanceof ComponentEvent) {
                processComponentEvent((ComponentEvent)e);
                return;
            }
            if (e instanceof MouseEvent) {
                for (int i = 0; i < mouseListeners.size(); i++) {
                    MouseListener l = mouseListeners.get(i);
                    if (id == 500) l.mouseClicked((MouseEvent)e);
                    if (id == 501) l.mousePressed((MouseEvent)e);
                    if (id == 502) l.mouseReleased((MouseEvent)e);
                    if (id == 504) l.mouseEntered((MouseEvent)e);
                    if (id == 505) l.mouseExited((MouseEvent)e);
                }
            }
            if (e instanceof MouseEvent) {
                for (int i = 0; i < mousemotionListeners.size(); i++) {
                    MouseMotionListener l = mousemotionListeners.get(i);
                    if (id == 503) l.mouseMoved((MouseEvent)e);
                    if (id == 506) l.mouseDragged((MouseEvent)e);
                }
            }
            if (e instanceof KeyEvent) {
                for (int i = 0; i < keyListeners.size(); i++) {
                    KeyListener l = keyListeners.get(i);
                    if (id == 400) l.keyTyped((KeyEvent)e);
                    if (id == 401) l.keyPressed((KeyEvent)e);
                    if (id == 402) l.keyReleased((KeyEvent)e);
                }
            }
            if (e instanceof FocusEvent) {
                FocusListener[] listeners = getFocusListeners();
                for (int i = 0; i < listeners.length; i++) {
                    FocusListener l = listeners[i];
                    if (id == 1004) l.focusGained((FocusEvent)e);
                    if (id == 1005) l.focusLost((FocusEvent)e);
                }
            }
        }
        int id, x, y, width, height, columns;
        // Keep browser measurements out of the next layout's CSS inputs.
        private int requestedX, requestedY, requestedWidth, requestedHeight;
        boolean positioned, checked, dirty = true;
        boolean enabled = true, visible = true;
        String kind = "component", text = "", region = "", layout = "flow";
        Container parent;
        protected AccessibleContext accessibleContext;

        // The explicit owner matches the enclosing-instance constructor in
        // class files compiled against Component.AccessibleAWTComponent.
        public static class AccessibleAWTComponent extends AccessibleContext
                implements AccessibleComponent, java.io.Serializable {
            protected Component owner;
            public AccessibleAWTComponent(Component component) { owner = component; }
            public AccessibleRole getAccessibleRole() {
                if (owner instanceof Button) return AccessibleRole.PUSH_BUTTON;
                if (owner instanceof Label) return AccessibleRole.LABEL;
                if (owner instanceof Canvas) return AccessibleRole.CANVAS;
                if (owner instanceof TextComponent) return AccessibleRole.TEXT;
                if (owner instanceof Choice) return AccessibleRole.COMBO_BOX;
                if (owner instanceof List) return AccessibleRole.LIST;
                if (owner instanceof Scrollbar) return AccessibleRole.SCROLL_BAR;
                if (owner instanceof Checkbox) return ((Checkbox)owner).getCheckboxGroup() == null
                    ? AccessibleRole.CHECK_BOX : AccessibleRole.RADIO_BUTTON;
                return AccessibleRole.AWT_COMPONENT;
            }
            public String getAccessibleName() {
                String name = super.getAccessibleName();
                if (name == null && (owner instanceof Button || owner instanceof Label || owner instanceof Checkbox))
                    return owner.text;
                return name;
            }
            public AccessibleStateSet getAccessibleStateSet() {
                AccessibleStateSet states = new AccessibleStateSet();
                if (owner.isEnabled()) states.add(AccessibleState.ENABLED);
                if (owner.isVisible()) states.add(AccessibleState.VISIBLE);
                if (owner.isShowing()) states.add(AccessibleState.SHOWING);
                if (owner.isFocusTraversable()) states.add(AccessibleState.FOCUSABLE);
                if (owner.isFocusOwner()) states.add(AccessibleState.FOCUSED);
                if (owner instanceof Checkbox && owner.checked) states.add(AccessibleState.CHECKED);
                if (owner instanceof TextComponent && ((TextComponent)owner).isEditable())
                    states.add(AccessibleState.EDITABLE);
                return states;
            }
            public Accessible getAccessibleParent() {
                Accessible explicit = super.getAccessibleParent();
                return explicit == null ? owner.parent : explicit;
            }
            public int getAccessibleIndexInParent() {
                Container parent = owner.parent;
                if (parent != null) {
                    for (int i = 0; i < parent.getComponentCount(); i++)
                        if (parent.getComponent(i) == owner) return i;
                }
                return -1;
            }
            public int getAccessibleChildrenCount() { return 0; }
            public Accessible getAccessibleChild(int n) { return null; }
            public java.util.Locale getLocale() { return java.util.Locale.getDefault(); }
            public AccessibleComponent getAccessibleComponent() { return this; }
            public Accessible getAccessibleAt(java.awt.Point p) { return null; }
            public boolean contains(java.awt.Point p) { return owner.contains(p); }
            public boolean isVisible() { return owner.isVisible(); }
            public boolean isShowing() { return owner.isShowing(); }
            public boolean isEnabled() { return owner.isEnabled(); }
            public boolean isFocusTraversable() { return owner.isFocusTraversable(); }
            public void setEnabled(boolean value) { owner.setEnabled(value); }
            public void setVisible(boolean value) { owner.setVisible(value); }
            public void requestFocus() { owner.requestFocus(); }
            public void addFocusListener(FocusListener l) { owner.addFocusListener(l); }
            public void removeFocusListener(FocusListener l) { owner.removeFocusListener(l); }
            public java.awt.Rectangle getBounds() { return owner.getBounds(); }
            public void setBounds(java.awt.Rectangle r) { owner.setBounds(r); }
            public Dimension getSize() { return owner.getSize(); }
            public void setSize(Dimension size) { owner.setSize(size); }
            public java.awt.Point getLocation() { return owner.getLocation(); }
            public void setLocation(java.awt.Point p) { owner.setLocation(p); }
            public java.awt.Point getLocationOnScreen() {
                if (!owner.isShowing()) return null;
                java.awt.Point p = owner.getLocation();
                Container parent = owner.parent;
                while (parent != null) {
                    p.x += parent.getX();
                    p.y += parent.getY();
                    parent = parent.parent;
                }
                return p;
            }
            private java.awt.Color foreground, background;
            private java.awt.Font font;
            private java.awt.Cursor cursor;
            public java.awt.Color getForeground() { return foreground; }
            public java.awt.Color getBackground() { return background; }
            public java.awt.Font getFont() { return font; }
            public java.awt.Cursor getCursor() { return cursor; }
            public void setForeground(java.awt.Color value) { foreground = value; }
            public void setBackground(java.awt.Color value) { background = value; }
            public void setFont(java.awt.Font value) { font = value; }
            public void setCursor(java.awt.Cursor value) { cursor = value; }
            public java.awt.FontMetrics getFontMetrics(java.awt.Font value) {
                BufferedImage image = new BufferedImage(1, 1, BufferedImage.TYPE_INT_ARGB);
                Graphics g = image.createGraphics();
                java.awt.FontMetrics metrics = g.getFontMetrics(value);
                g.dispose();
                return metrics;
            }
        }
        public Component() {
            if (count == 65535) throw new IllegalStateException("too many browser components");
            if (count + 1 == nodes.length) {
                Component[] larger = new Component[nodes.length * 2];
                System.arraycopy(nodes, 0, larger, 0, nodes.length);
                nodes = larger;
            }
            id = ++count;
            nodes[id] = this;
        }
        public void add(PopupMenu menu) {
            if (menu.owner != null) ((MenuContainer)menu.owner).remove(menu);
            menu.owner = this;
            popupCount++;
        }
        public void remove(MenuComponent menu) {
            if (menu != null && menu.owner == this) {
                if (menu instanceof PopupMenu) popupCount--;
                if (popup == menu) popup = null;
                menu.owner = null;
            }
        }
        Component host() { return parent; }
        boolean acceptsInput() {
            Dialog modal = activeModal();
            Component c = this;
            while (c != null && c.visible && c.enabled) {
                if (modal != null && c == modal) return true;
                if (c instanceof PopupMenu && c != popup) return false;
                if (c == appletRoot || c instanceof Window) return modal == null;
                c = c.host();
            }
            return false;
        }
        public Container getParent() { return parent; }
        public boolean isShowing() { return visible && (this == appletRoot || this instanceof Window || (parent != null && parent.isShowing())); }
        public AccessibleContext getAccessibleContext() {
            if (accessibleContext == null) accessibleContext = new AccessibleAWTComponent(this);
            return accessibleContext;
        }
        public void setSize(int w, int h) {
            requestedWidth = w;
            requestedHeight = h;
            applyBounds(x, y, w, h);
            repaint();
        }
        private ComponentOrientation orientation = ComponentOrientation.UNKNOWN;
        public ComponentOrientation getComponentOrientation() { return orientation; }
        public void setComponentOrientation(ComponentOrientation value) {
            if (value == null) throw new NullPointerException();
            orientation = value;
        }
        public void applyComponentOrientation(ComponentOrientation value) { setComponentOrientation(value); }
        public int getBaseline(int w, int h) {
            if (w < 0 || h < 0) throw new IllegalArgumentException();
            return -1;
        }
        private Dimension preferred, minimum;
        public void setMinimumSize(Dimension size) { minimum = size; }
        public boolean isMinimumSizeSet() { return minimum != null; }
        public Dimension getMinimumSize() { return minimum == null ? getSize() : new Dimension(minimum); }
        public void setPreferredSize(Dimension size) { preferred = size; }
        public boolean isPreferredSizeSet() { return preferred != null; }
        public Dimension getPreferredSize() { return preferred == null ? getSize() : new Dimension(preferred); }
        public void resize(int w, int h) { setSize(w, h); }
        public void setSize(Dimension d) { setSize(d.width, d.height); }
        public Dimension getSize() { return new Dimension(width, height); }
        public java.awt.Point getLocation() { return new java.awt.Point(x, y); }
        public void setLocation(java.awt.Point p) { setLocation((int)p.getX(), (int)p.getY()); }
        public java.awt.Rectangle getBounds() { return new java.awt.Rectangle(x, y, width, height); }
        public java.awt.Rectangle getBounds(java.awt.Rectangle result) {
            if (result == null) return getBounds();
            result.setBounds(x, y, width, height);
            return result;
        }
        public java.awt.Point getLocation(java.awt.Point result) {
            if (result == null) return getLocation();
            result.setLocation(x, y);
            return result;
        }
        public Dimension getSize(Dimension result) {
            if (result == null) return getSize();
            result.setSize(width, height);
            return result;
        }
        public boolean contains(int px, int py) {
            return px >= 0 && py >= 0 && px < width && py < height;
        }
        public boolean contains(java.awt.Point p) { return contains(p.x, p.y); }
        public Component getComponentAt(int px, int py) { return contains(px, py) ? this : null; }
        public Component getComponentAt(java.awt.Point p) { return getComponentAt(p.x, p.y); }
        public void setBounds(java.awt.Rectangle r) { setBounds((int)r.getX(), (int)r.getY(), (int)r.getWidth(), (int)r.getHeight()); }
        public int getWidth() { return width; }
        public int getHeight() { return height; }
        public int getX() { return x; }
        public int getY() { return y; }
        public void setLocation(int a, int b) {
            requestedX = a;
            requestedY = b;
            positioned = true;
            applyBounds(a, b, width, height);
        }
        private void applyBounds(int a, int b, int w, int h) {
            boolean moved = x != a || y != b;
            boolean resized = width != w || height != h;
            x = a;
            y = b;
            width = w;
            height = h;
            if (resized) postComponentEvent(101);
            if (moved) postComponentEvent(100);
        }
        public void setBounds(int a, int b, int w, int h) {
            requestedX = a;
            requestedY = b;
            requestedWidth = w;
            requestedHeight = h;
            positioned = true;
            applyBounds(a, b, w, h);
            repaint();
        }
        public void setVisible(boolean v) {
            if (visible == v) return;
            visible = v;
            postComponentEvent(v ? 102 : 103);
            if (!v) releaseFocus();
        }
        public void show() { setVisible(true); }
        public void show(boolean v) { setVisible(v); }
        public void hide() { setVisible(false); }
        public boolean isVisible() { return visible; }
        public void setEnabled(boolean v) { enabled = v; if (!v) releaseFocus(); }
        public boolean isEnabled() { return enabled; }
        public void repaint() { dirty = true; }
        public void paint(Graphics g) {}
        void handle(int op, String value) {}
        void render() throws Exception {
            String name = accessibleContext == null ? null : accessibleContext.getAccessibleName();
            String description = accessibleContext == null ? null : accessibleContext.getAccessibleDescription();
            String msg = kind + "\t" + id + "\t" + (host() == null ? 0 : host().id)
                + "\t" + requestedX + "\t" + requestedY + "\t" + requestedWidth + "\t" + requestedHeight
                + "\t" + positioned + "\t" + visible + "\t" + enabled + "\t" + checked
                + "\t" + layout + "\t" + region.replace('\t', ' ') + "\t" + columns
                + "\t" + (name == null ? "" : name.replace('\t', ' '))
                + "\t" + (description == null ? "" : description.replace('\t', ' '))
                + "\t" + text;
            exchange(msg.toCharArray(), null, null);
            if (orientation != ComponentOrientation.UNKNOWN)
                send("direction\t" + id + "\t" + (orientation.isLeftToRight() ? "ltr" : "rtl"));
            int mask = inputMask();
            if (mask != 0) send("input\t" + id + "\t" + mask);
            if (dirty && visible && (this instanceof Canvas || this instanceof Applet || kind.equals("component"))) {
                dirty = false;
                int w = width > 0 ? width : 320;
                int h = height > 0 ? height : 200;
                if (w > 4096 || h > 4096) throw new IllegalArgumentException("canvas exceeds 4096");
                BufferedImage image = new BufferedImage(w, h, BufferedImage.TYPE_INT_ARGB);
                Graphics g = image.createGraphics();
                g.setColor(java.awt.Color.black);
                paint(g);
                g.dispose();
                ByteArrayOutputStream out = new ByteArrayOutputStream();
                ImageIO.write(image, "png", out);
                exchange(null, out.toByteArray(), null);
            }
        }
    }

    static void send(String message) { exchange(message.toCharArray(), null, null); }

    public interface LayoutManager {}
    public interface LayoutManager2 extends LayoutManager {
        void addLayoutComponent(Component component, Object constraints);
    }

    public static class Insets implements Cloneable, java.io.Serializable {
        public int top, left, bottom, right;
        public Insets(int t, int l, int b, int r) { set(t, l, b, r); }
        public void set(int t, int l, int b, int r) { top = t; left = l; bottom = b; right = r; }
        public Object clone() { return new Insets(top, left, bottom, right); }
        public boolean equals(Object other) {
            if (!(other instanceof Insets)) return false;
            Insets i = (Insets)other;
            return top == i.top && left == i.left && bottom == i.bottom && right == i.right;
        }
        public int hashCode() {
            int x = left + bottom;
            int y = right + top;
            int a = x * (x + 1) / 2 + left;
            int b = y * (y + 1) / 2 + top;
            return (a + b) * (a + b + 1) / 2 + b;
        }
        public String toString() {
            return "java.awt.Insets[top=" + top + ",left=" + left + ",bottom=" + bottom + ",right=" + right + "]";
        }
    }

    public static class GridBagConstraints implements Cloneable, java.io.Serializable {
        public int gridx, gridy, gridwidth, gridheight, anchor, fill, ipadx, ipady;
        public double weightx, weighty;
        public Insets insets;
        public GridBagConstraints() {
            this(-1, -1, 1, 1, 0.0, 0.0, 10, 0, new Insets(0, 0, 0, 0), 0, 0);
        }
        public GridBagConstraints(int x, int y, int w, int h, double wx, double wy,
                int a, int f, Insets margin, int px, int py) {
            gridx = x; gridy = y; gridwidth = w; gridheight = h;
            weightx = wx; weighty = wy; anchor = a; fill = f;
            insets = margin; ipadx = px; ipady = py;
        }
        public Object clone() {
            return new GridBagConstraints(gridx, gridy, gridwidth, gridheight, weightx, weighty,
                anchor, fill, (Insets)insets.clone(), ipadx, ipady);
        }
    }

    public static class GridBagLayout implements LayoutManager2 {
        public int[] columnWidths, rowHeights;
        public double[] columnWeights, rowWeights;
        protected GridBagConstraints defaultConstraints = new GridBagConstraints();
        private java.util.HashMap<Component,GridBagConstraints> values =
            new java.util.HashMap<Component,GridBagConstraints>();

        private int originX, originY;
        private boolean rtl, measured;
        private int[][] sizes = new int[2][0];
        private double[][] weights = new double[2][0];

        void measure(char[] data) {
            measured = true;
            originX = readInt(data, 2);
            originY = readInt(data, 4);
            rtl = data[6] != 0;
            int pos = 9;
            for (int axis = 0; axis < 2; axis++) {
                int n = data[7 + axis];
                sizes[axis] = new int[n];
                weights[axis] = new double[n];
                for (int i = 0; i < n; i++) {
                    sizes[axis][i] = readInt(data, pos);
                    long bits = ((long)readInt(data, pos + 4) << 32) | (readInt(data, pos + 2) & 0xffffffffL);
                    weights[axis][i] = Double.longBitsToDouble(bits);
                    pos += 6;
                }
            }
        }
        public java.awt.Point getLayoutOrigin() { return new java.awt.Point(originX, originY); }
        public int[][] getLayoutDimensions() {
            int[][] copy = new int[2][];
            for (int axis = 0; axis < 2; axis++) {
                int n = sizes[axis].length;
                copy[axis] = new int[n];
                System.arraycopy(sizes[axis], 0, copy[axis], 0, n);
            }
            return copy;
        }
        public double[][] getLayoutWeights() {
            double[][] copy = new double[2][];
            for (int axis = 0; axis < 2; axis++) {
                int n = weights[axis].length;
                copy[axis] = new double[n];
                System.arraycopy(weights[axis], 0, copy[axis], 0, n);
            }
            return copy;
        }
        public java.awt.Point location(int x, int y) {
            int col = 0, row = 0;
            int edge = originX;
            if (rtl) {
                col = sizes[0].length;
                while (col > 0 && edge <= x) edge += sizes[0][--col];
            } else {
                while (col < sizes[0].length && edge + sizes[0][col] <= x) edge += sizes[0][col++];
            }
            edge = originY;
            while (row < sizes[1].length && edge + sizes[1][row] <= y) edge += sizes[1][row++];
            return new java.awt.Point(col, row);
        }

        // Applications commonly mutate a single constraints object between adds.
        public void setConstraints(Component c, GridBagConstraints value) {
            values.put(c, (GridBagConstraints)value.clone());
        }
        protected GridBagConstraints lookupConstraints(Component c) {
            GridBagConstraints value = values.get(c);
            if (value == null) {
                setConstraints(c, defaultConstraints);
                value = values.get(c);
            }
            return value;
        }
        public GridBagConstraints getConstraints(Component c) {
            return (GridBagConstraints)lookupConstraints(c).clone();
        }
        public void addLayoutComponent(Component c, Object value) {
            if (value != null) {
                if (!(value instanceof GridBagConstraints)) throw new IllegalArgumentException();
                setConstraints(c, (GridBagConstraints)value);
            }
        }
        public void removeLayoutComponent(Component c) { values.remove(c); }
        public float getLayoutAlignmentX(Container parent) { return 0.5f; }
        public float getLayoutAlignmentY(Container parent) { return 0.5f; }
        public void invalidateLayout(Container parent) {}
        private void tracks(int id, int axis, int[] sizes, double[] weights) {
            int n = sizes == null ? 0 : sizes.length;
            int m = weights == null ? 0 : weights.length;
            for (int i = 0; i < Math.max(n, m); i++) {
                int size = i < n ? sizes[i] : -1;
                double weight = i < m ? weights[i] : 0.0;
                send("bagtrack\t" + id + "\t" + axis + "\t" + i + "\t" + size + "\t" + weight);
            }
        }
        void render(Container parent) {
            send("bag\t" + parent.id + "\t" + measured);
            tracks(parent.id, 0, columnWidths, columnWeights);
            tracks(parent.id, 1, rowHeights, rowWeights);
            for (int i = 0; i < parent.getComponentCount(); i++) {
                Component child = parent.getComponent(i);
                if (child.visible) {
                    GridBagConstraints g = lookupConstraints(child);
                    Insets m = g.insets;
                    Dimension min = child.isMinimumSizeSet() ? child.getMinimumSize() : null;
                    int baseline = -1;
                    if (g.anchor >= 256 && g.anchor <= 768) {
                        Dimension size = child.getPreferredSize();
                        baseline = child.getBaseline(Math.max(0, size.width + g.ipadx),
                            Math.max(0, size.height + g.ipady));
                    }
                    send("bagcell\t" + parent.id + "\t" + child.id + "\t" + g.gridx + "\t" + g.gridy
                        + "\t" + g.gridwidth + "\t" + g.gridheight + "\t" + g.weightx + "\t" + g.weighty
                        + "\t" + g.anchor + "\t" + g.fill + "\t" + m.top + "\t" + m.left + "\t" + m.bottom
                        + "\t" + m.right + "\t" + g.ipadx + "\t" + g.ipady
                        + "\t" + (min == null ? -1 : min.width) + "\t" + (min == null ? -1 : min.height)
                        + "\t" + baseline);
                }
            }
        }
    }
    public static class CardLayout implements LayoutManager {
        private int hgap, vgap;
        public CardLayout() {}
        public CardLayout(int h, int v) { hgap = h; vgap = v; }
        public int getHgap() { return hgap; }
        public int getVgap() { return vgap; }
        public void setHgap(int n) { hgap = n; }
        public void setVgap(int n) { vgap = n; }
        private int current(Container parent) {
            if (parent.getLayout() != this) throw new IllegalArgumentException("wrong layout");
            for (int i = 0; i < parent.getComponentCount(); i++) {
                if (parent.getComponent(i).isVisible()) return i;
            }
            return -1;
        }
        private void display(Container parent, int index) {
            if (parent.getLayout() != this) throw new IllegalArgumentException("wrong layout");
            for (int i = 0; i < parent.getComponentCount(); i++) {
                parent.getComponent(i).setVisible(i == index);
            }
        }
        public void first(Container parent) { display(parent, 0); }
        public void last(Container parent) { display(parent, parent.getComponentCount() - 1); }
        public void next(Container parent) {
            int i = current(parent) + 1;
            display(parent, i == parent.getComponentCount() ? 0 : i);
        }
        public void previous(Container parent) {
            int i = current(parent) - 1;
            display(parent, i < 0 ? parent.getComponentCount() - 1 : i);
        }
        public void show(Container parent, String name) {
            if (parent.getLayout() != this) throw new IllegalArgumentException("wrong layout");
            for (int i = parent.getComponentCount() - 1; i >= 0; i--) {
                if (parent.getComponent(i).region.equals(name)) {
                    display(parent, i);
                    return;
                }
            }
        }
    }
    public static class ScrollPaneAdjustable implements Adjustable {
        private ScrollPane pane;
        private int axis, value, unit = 1, block = 10;
        private java.util.ArrayList<AdjustmentListener> listeners = new java.util.ArrayList<AdjustmentListener>();
        ScrollPaneAdjustable(ScrollPane p, int direction) { pane = p; axis = direction; }
        public int getOrientation() { return axis; }
        public int getMinimum() { return 0; }
        public int getVisibleAmount() { return axis == 0 ? pane.width : pane.height; }
        public int getMaximum() {
            if (pane.getComponentCount() == 0) return getVisibleAmount();
            Component child = pane.getComponent(0);
            return Math.max(getVisibleAmount(), axis == 0 ? child.width : child.height);
        }
        public int getUnitIncrement() { return unit; }
        public void setUnitIncrement(int n) { unit = n; }
        public int getBlockIncrement() { return block; }
        public void setBlockIncrement(int n) { block = n; }
        public void setMinimum(int n) { throw new IllegalArgumentException("managed by ScrollPane"); }
        public void setMaximum(int n) { throw new IllegalArgumentException("managed by ScrollPane"); }
        public void setVisibleAmount(int n) { throw new IllegalArgumentException("managed by ScrollPane"); }
        public void addAdjustmentListener(AdjustmentListener l) { if (l != null) listeners.add(l); }
        public void removeAdjustmentListener(AdjustmentListener l) { listeners.remove(l); }
        public int getValue() { return value; }
        public void setValue(int n) { pane.pending = true; update(n); }
        void update(int n) {
            int next = Math.max(0, Math.min(n, getMaximum() - getVisibleAmount()));
            if (next == value) return;
            value = next;
            AdjustmentEvent e = new AdjustmentEvent(this, 601, 5, value);
            for (int i = 0; i < listeners.size(); i++) listeners.get(i).adjustmentValueChanged(e);
        }
    }
    public static class ScrollPane extends Container {
        private ScrollPaneAdjustable horizontal = new ScrollPaneAdjustable(this, 0);
        private ScrollPaneAdjustable vertical = new ScrollPaneAdjustable(this, 1);
        private int policy;
        private boolean wheel = true;
        boolean pending = true;
        public ScrollPane() { this(0); }
        public ScrollPane(int bars) {
            checkDisplay();
            if (bars < 0 || bars > 2) throw new IllegalArgumentException();
            kind = "scrollpane";
            policy = bars;
            setSize(100, 100);
            super.setLayout(null);
        }
        public int getScrollbarDisplayPolicy() { return policy; }
        public boolean isWheelScrollingEnabled() { return wheel; }
        public void setWheelScrollingEnabled(boolean v) { wheel = v; }
        public Adjustable getHAdjustable() { return horizontal; }
        public Adjustable getVAdjustable() { return vertical; }
        public Dimension getViewportSize() { return getSize(); }
        public java.awt.Point getScrollPosition() {
            if (getComponentCount() == 0) throw new NullPointerException("no child");
            return new java.awt.Point(horizontal.getValue(), vertical.getValue());
        }
        public void setScrollPosition(java.awt.Point p) { setScrollPosition((int)p.getX(), (int)p.getY()); }
        public void setScrollPosition(int x, int y) {
            if (getComponentCount() == 0) throw new NullPointerException("no child");
            horizontal.setValue(x);
            vertical.setValue(y);
        }
        Component insert(Component child, Object constraints, int index) {
            if (index > 0) throw new IllegalArgumentException();
            if (getComponentCount() > 0) remove(0);
            Component result = super.insert(child, constraints, index);
            setScrollPosition(0, 0);
            return result;
        }
        void render() throws Exception {
            super.render();
            send("scroll\t" + id + "\t" + policy + "\t" + wheel + "\t" + pending
                + "\t" + horizontal.getValue() + "\t" + vertical.getValue());
            pending = false;
        }
        void handle(int op, String value) {
            if (op != 10) return;
            int comma = value.indexOf(",");
            if (comma < 0) return;
            horizontal.update(number(value.substring(0, comma)));
            vertical.update(number(value.substring(comma + 1)));
        }
    }
    public static class GridLayout implements LayoutManager {
        int rows, cols, hgap, vgap;
        public GridLayout() { this(1, 0); }
        public GridLayout(int r, int c) { this(r, c, 0, 0); }
        public GridLayout(int r, int c, int h, int v) {
            if (r == 0 && c == 0) throw new IllegalArgumentException();
            rows = r; cols = c; hgap = h; vgap = v;
        }
        public int getRows() { return rows; }
        public int getColumns() { return cols; }
        public int getHgap() { return hgap; }
        public int getVgap() { return vgap; }
        public void setRows(int r) {
            if (r == 0 && cols == 0) throw new IllegalArgumentException();
            rows = r;
        }
        public void setColumns(int c) {
            if (c == 0 && rows == 0) throw new IllegalArgumentException();
            cols = c;
        }
        public void setHgap(int h) { hgap = h; }
        public void setVgap(int v) { vgap = v; }
    }
    public static class FlowLayout implements LayoutManager {
        private int align, hgap, vgap;
        public FlowLayout() { this(1); }
        public FlowLayout(int align) { this(align, 5, 5); }
        public FlowLayout(int a, int h, int v) { align = a; hgap = h; vgap = v; }
        public int getAlignment() { return align; }
        public void setAlignment(int a) { align = a; }
        public int getHgap() { return hgap; }
        public int getVgap() { return vgap; }
        public void setHgap(int h) { hgap = h; }
        public void setVgap(int v) { vgap = v; }
    }
    public static class BorderLayout implements LayoutManager {
        private int hgap, vgap;
        public BorderLayout() {}
        public BorderLayout(int h, int v) { hgap = h; vgap = v; }
        public int getHgap() { return hgap; }
        public int getVgap() { return vgap; }
        public void setHgap(int h) { hgap = h; }
        public void setVgap(int v) { vgap = v; }
    }
    public static class ContainerEvent extends ComponentEvent {
        private Component child;
        public ContainerEvent(Container parent, int id, Component child) {
            super(parent, id);
            this.child = child;
        }
        public Container getContainer() { return (Container)getComponent(); }
        public Component getChild() { return child; }
    }
    public interface ContainerListener extends java.util.EventListener {
        void componentAdded(ContainerEvent e);
        void componentRemoved(ContainerEvent e);
    }
    public static abstract class ContainerAdapter implements ContainerListener {
        public void componentAdded(ContainerEvent e) {}
        public void componentRemoved(ContainerEvent e) {}
    }
    public static class Container extends Component {
        public static class AccessibleAWTContainer extends AccessibleAWTComponent {
            public AccessibleAWTContainer(Container parent) { super(parent); }
            public int getAccessibleChildrenCount() { return ((Container)owner).getComponentCount(); }
            public Accessible getAccessibleChild(int n) {
                if (n < 0 || n >= getAccessibleChildrenCount()) return null;
                return ((Container)owner).getComponent(n);
            }
            public Accessible getAccessibleAt(java.awt.Point p) { return owner.getComponentAt(p); }
        }
        public AccessibleContext getAccessibleContext() {
            if (accessibleContext == null) accessibleContext = new AccessibleAWTContainer(this);
            return accessibleContext;
        }
        private boolean cycleRoot;
        private FocusTraversalPolicy traversalPolicy;
        public boolean isFocusCycleRoot() {
            return cycleRoot || this instanceof Window || this == appletRoot;
        }
        public boolean isFocusCycleRoot(Container root) {
            return (isFocusCycleRoot() && root == this) || super.isFocusCycleRoot(root);
        }
        public void setFocusCycleRoot(boolean value) { cycleRoot = value; }
        public boolean isFocusTraversalPolicySet() { return traversalPolicy != null; }
        public void setFocusTraversalPolicy(FocusTraversalPolicy policy) { traversalPolicy = policy; }
        public FocusTraversalPolicy getFocusTraversalPolicy() {
            if (!isFocusCycleRoot()) return null;
            if (traversalPolicy != null) return traversalPolicy;
            Container ancestor = getFocusCycleRootAncestor();
            if (ancestor != null) return ancestor.getFocusTraversalPolicy();
            return KeyboardFocusManager.getCurrentKeyboardFocusManager().getDefaultFocusTraversalPolicy();
        }
        boolean customTraversal() {
            if (traversalPolicy != null || cycleRoot) return true;
            return KeyboardFocusManager.getCurrentKeyboardFocusManager().custom;
        }
        public void transferFocusDownCycle() {
            if (!isFocusCycleRoot()) return;
            Component target = getFocusTraversalPolicy().getDefaultComponent(this);
            if (target != null && isAncestorOf(target)) target.requestFocusInWindow();
        }
        private java.util.ArrayList<ContainerListener> containerListeners;
        public void addContainerListener(ContainerListener listener) {
            if (listener == null) return;
            if (containerListeners == null) containerListeners = new java.util.ArrayList<ContainerListener>();
            containerListeners.add(listener);
        }
        public void removeContainerListener(ContainerListener listener) {
            if (containerListeners != null && listener != null) containerListeners.remove(listener);
        }
        public ContainerListener[] getContainerListeners() {
            int n = containerListeners == null ? 0 : containerListeners.size();
            ContainerListener[] result = new ContainerListener[n];
            for (int i = 0; i < n; i++) result[i] = containerListeners.get(i);
            return result;
        }
        public void dispatchEvent(AWTEvent e) {
            if (e instanceof ContainerEvent) processContainerEvent((ContainerEvent)e);
            else super.dispatchEvent(e);
        }
        protected void processContainerEvent(ContainerEvent e) {
            ContainerListener[] listeners = getContainerListeners();
            for (int i = 0; i < listeners.length; i++) {
                if (e.getID() == 300) listeners[i].componentAdded(e);
                if (e.getID() == 301) listeners[i].componentRemoved(e);
            }
        }
        private void notifyContainer(int id, Component child) {
            if (containerListeners != null && containerListeners.size() > 0)
                dispatchEvent(new ContainerEvent(this, id, child));
        }
        public boolean isAncestorOf(Component child) {
            Component c = child == null ? null : child.parent;
            while (c != null && c != this) c = c.parent;
            return c != null;
        }
        private java.util.ArrayList<Component> children = new java.util.ArrayList<Component>();
        private LayoutManager manager = new FlowLayout();
        public LayoutManager getLayout() { return manager; }
        public void setLayout(LayoutManager manager) {
            this.manager = manager;
            if (manager instanceof GridBagLayout) { layout = "gridbag"; return; }
            if (manager instanceof CardLayout) { layout = "card"; return; }
            if (manager instanceof GridLayout) { layout = "grid"; return; }
            layout = manager == null ? "fixed" : (manager instanceof BorderLayout ? "border" : "flow");
        }
        public void applyComponentOrientation(ComponentOrientation value) {
            super.applyComponentOrientation(value);
            for (int i = 0; i < children.size(); i++) children.get(i).applyComponentOrientation(value);
        }
        public Component getComponentAt(int px, int py) {
            if (!contains(px, py)) return null;
            for (int i = 0; i < children.size(); i++) {
                Component child = children.get(i);
                if (child.visible && child.contains(px - child.x, py - child.y)) return child;
            }
            return this;
        }
        public Component findComponentAt(int px, int py) {
            if (!visible) return null;
            Component child = getComponentAt(px, py);
            if (child != this && child instanceof Container)
                return ((Container)child).findComponentAt(px - child.x, py - child.y);
            return child;
        }
        public Component findComponentAt(java.awt.Point p) { return findComponentAt(p.x, p.y); }
        public int getComponentCount() { return children.size(); }
        public Component getComponent(int i) { return children.get(i); }
        public Component[] getComponents() {
            Component[] result = new Component[children.size()];
            for (int i = 0; i < result.length; i++) result[i] = children.get(i);
            return result;
        }
        public void remove(int i) {
            Component child = children.remove(i);
            child.parent = null;
            child.releaseFocus();
            if (manager instanceof GridBagLayout) ((GridBagLayout)manager).removeLayoutComponent(child);
            if (manager instanceof CardLayout && child.visible && children.size() > 0) {
                children.get(i % children.size()).setVisible(true);
            }
            notifyContainer(301, child);
        }
        public void remove(Component child) {
            int index = children.indexOf(child);
            if (index >= 0) remove(index);
        }
        public void removeAll() { while (children.size() > 0) remove(children.size() - 1); }
        public Component add(Component child) { return add(child, -1); }
        public Component add(Component child, int index) { return insert(child, null, index); }
        Component insert(Component child, Object constraints, int index) {
            Component ancestor = this;
            while (ancestor != null) {
                if (child == ancestor) throw new IllegalArgumentException();
                ancestor = ancestor.parent;
            }
            if (index < -1 || index > children.size()) throw new IllegalArgumentException();
            if (child.parent != null) child.parent.remove(child);
            child.region = constraints instanceof String ? (String)constraints : "";
            if (manager instanceof CardLayout) child.setVisible(children.size() == 0);
            if (child.isPreferredSizeSet()) child.setSize(child.getPreferredSize());
            child.parent = this;
            child.repaint();
            if (index == -1) children.add(child); else children.add(index, child);
            if (manager instanceof LayoutManager2) ((LayoutManager2)manager).addLayoutComponent(child, constraints);
            notifyContainer(300, child);
            return child;
        }
        public void add(Component child, Object constraints) { add(child, constraints, -1); }
        public void add(Component child, Object constraints, int index) {
            if (manager instanceof GridBagLayout && constraints != null && !(constraints instanceof GridBagConstraints))
                throw new IllegalArgumentException();
            if (manager instanceof CardLayout && constraints != null && !(constraints instanceof String))
                throw new IllegalArgumentException();
            insert(child, constraints, index);
        }
        public Component add(String constraints, Component child) { add(child, constraints); return child; }
        void render() throws Exception {
            super.render();
            if (manager instanceof GridBagLayout) {
                ((GridBagLayout)manager).render(this);
            } else if (manager instanceof CardLayout) {
                CardLayout cards = (CardLayout)manager;
                send("cardgap\t" + id + "\t" + cards.getHgap() + "\t" + cards.getVgap());
            } else if (manager instanceof FlowLayout) {
                FlowLayout flow = (FlowLayout)manager;
                send("flow\t" + id + "\t" + flow.getAlignment() + "\t" + flow.getHgap() + "\t" + flow.getVgap());
            } else if (manager instanceof BorderLayout) {
                BorderLayout border = (BorderLayout)manager;
                send("border\t" + id + "\t0\t" + border.getHgap() + "\t" + border.getVgap());
            } else if (manager instanceof GridLayout) {
                GridLayout grid = (GridLayout)manager;
                int n = children.size();
                int cols = grid.rows > 0 ? (n + grid.rows - 1) / grid.rows : grid.cols;
                send("grid\t" + id + "\t" + cols + "\t" + grid.hgap + "\t" + grid.vgap);
            }
            for (int i = 0; i < children.size(); ++i) children.get(i).render();
        }
    }
    public static class Panel extends Container {
        public static class AccessibleAWTPanel extends AccessibleAWTContainer {
            public AccessibleAWTPanel(Panel panel) { super(panel); }
            public AccessibleRole getAccessibleRole() { return AccessibleRole.PANEL; }
        }
        public AccessibleContext getAccessibleContext() {
            if (accessibleContext == null) accessibleContext = new AccessibleAWTPanel(this);
            return accessibleContext;
        }
        public Panel() { kind = "panel"; }
        public Panel(LayoutManager layout) { this(); setLayout(layout); }
    }
    public static class WindowEvent extends ComponentEvent {
        public WindowEvent(Window w, int id) { super(w, id); }
        public Window getWindow() { return (Window)getSource(); }
    }
    public interface WindowListener extends java.util.EventListener {
        void windowOpened(WindowEvent e);
        void windowClosing(WindowEvent e);
        void windowClosed(WindowEvent e);
        void windowIconified(WindowEvent e);
        void windowDeiconified(WindowEvent e);
        void windowActivated(WindowEvent e);
        void windowDeactivated(WindowEvent e);
    }
    public static class WindowAdapter implements WindowListener {
        public void windowOpened(WindowEvent e) {}
        public void windowClosing(WindowEvent e) {}
        public void windowClosed(WindowEvent e) {}
        public void windowIconified(WindowEvent e) {}
        public void windowDeiconified(WindowEvent e) {}
        public void windowActivated(WindowEvent e) {}
        public void windowDeactivated(WindowEvent e) {}
    }
    public static class Window extends Container {
        private java.util.ArrayList<WindowListener> listeners = new java.util.ArrayList<WindowListener>();
        private boolean opened;
        public void addWindowListener(WindowListener l) { if (l != null) listeners.add(l); }
        public void removeWindowListener(WindowListener l) { listeners.remove(l); }
        void notifyWindow(int id) {
            WindowEvent e = new WindowEvent(this, id);
            for (int i = 0; i < listeners.size(); i++) {
                WindowListener l = listeners.get(i);
                if (id == 200) l.windowOpened(e);
                if (id == 201) l.windowClosing(e);
                if (id == 202) l.windowClosed(e);
                if (id == 205) l.windowActivated(e);
                if (id == 206) l.windowDeactivated(e);
            }
        }
        public Component getFocusOwner() { return isAncestorOf(focusOwner) || focusOwner == this ? focusOwner : null; }
        public boolean isFocused() { return getFocusOwner() != null; }
        public boolean isActive() {
            Dialog modal = activeModal();
            return modal == null ? this == activeFrame : this == modal;
        }
        public boolean isDisplayable() { return opened; }
        public static Window[] getWindows() { return windowsOf(null); }
        public Window[] getOwnedWindows() { return windowsOf(this); }
        private static Window[] windowsOf(Window parent) {
            java.util.ArrayList<Window> matches = new java.util.ArrayList<Window>();
            for (int i = 1; i <= count; i++) {
                if (nodes[i] instanceof Window) {
                    Window w = (Window)nodes[i];
                    if (parent == null || w.owner == parent) matches.add(w);
                }
            }
            Window[] result = new Window[matches.size()];
            for (int i = 0; i < result.length; i++) result[i] = matches.get(i);
            return result;
        }
        public void toFront() {
            if (visible && this instanceof Frame && activeModal() == null) activate((Frame)this);
        }
        public void toBack() {
            if (this != activeFrame || activeModal() != null) return;
            for (int i = frames.size() - 1; i >= 0; i--) {
                Frame f = frames.get(i);
                if (f != this && f.visible) { activate(f); return; }
            }
        }
        Window owner;
        public Window getOwner() { return owner; }
        public void hide() { setVisible(false); }
        public void pack() {}
        public void dispose() {
            setVisible(false);
            for (int i = dialogs.size() - 1; i >= 0; i--) {
                Dialog d = dialogs.get(i);
                if (d.owner == this) d.dispose();
            }
            if (this instanceof Frame) frames.remove(this);
            if (opened) {
                opened = false;
                notifyWindow(202);
            }
        }
        public void setVisible(boolean v) {
            if (v && disconnected) return;
            super.setVisible(v);
            if (!v && this == activeFrame) activateRemaining();
            if (v) {
                if (this instanceof Frame && !opened) frames.add((Frame)this);
                if (!opened) {
                    opened = true;
                    notifyWindow(200);
                }
                if (visible && this instanceof Frame) activate((Frame)this);
            }
        }
        public void show() { setVisible(true); }
    }
    public interface MenuContainer {
        void remove(MenuComponent child);
    }
    public static class MenuComponent extends Selectable {
        Component owner;
        private java.util.ArrayList<MenuComponent> entries = new java.util.ArrayList<MenuComponent>();
        public MenuComponent() { checkDisplay(); }
        Component host() { return owner; }
        int sizeOfMenu() { return entries.size(); }
        MenuComponent entry(int i) { return entries.get(i); }
        void insertEntry(MenuComponent child, int i) {
            if (i < 0) throw new IllegalArgumentException();
            Component p = this;
            while (p != null) {
                if (p == child) throw new IllegalArgumentException();
                p = p.host();
            }
            if (child.owner != null) ((MenuContainer)child.owner).remove(child);
            entries.add(Math.min(i, entries.size()), child);
            child.owner = this;
        }
        public void remove(int i) {
            MenuComponent item = entries.remove(i);
            item.owner = null;
        }
        public void remove(MenuComponent item) {
            if (entries.remove(item)) item.owner = null;
        }
        void render() throws Exception {
            super.render();
            for (int i = 0; i < entries.size(); i++) entries.get(i).render();
        }
    }
    public static class MenuBar extends MenuComponent implements MenuContainer {
        private Menu help;
        public MenuBar() { kind = "menubar"; }
        public Menu add(Menu m) { insertEntry(m, sizeOfMenu()); return m; }
        public Menu getMenu(int i) { return (Menu)entry(i); }
        public int getMenuCount() { return sizeOfMenu(); }
        public Menu getHelpMenu() { return help; }
        public void setHelpMenu(Menu menu) {
            if (help != null) remove(help);
            if (menu != null) add(menu);
            help = menu;
        }
    }
    public static class MenuShortcut {
        private int key;
        private boolean shift;
        public MenuShortcut(int key) { this(key, false); }
        public MenuShortcut(int key, boolean shift) { this.key = key; this.shift = shift; }
        public int getKey() { return key; }
        public boolean usesShiftModifier() { return shift; }
        public boolean equals(MenuShortcut other) {
            return other != null && other.key == key && other.shift == shift;
        }
        public boolean equals(Object other) {
            return other instanceof MenuShortcut && equals((MenuShortcut)other);
        }
        public int hashCode() { return shift ? ~key : key; }
    }
    public static class MenuItem extends MenuComponent {
        private MenuShortcut shortcut;
        public MenuItem(String label, MenuShortcut shortcut) { this(label); this.shortcut = shortcut; }
        public MenuShortcut getShortcut() { return shortcut; }
        public void setShortcut(MenuShortcut shortcut) { this.shortcut = shortcut; }
        public void deleteShortcut() { shortcut = null; }
        void render() throws Exception {
            if (shortcut == null) columns = 0;
            else columns = shortcut.usesShiftModifier() ? -shortcut.getKey() : shortcut.getKey();
            super.render();
        }
        public MenuItem() { this(""); }
        public MenuItem(String label) { kind = "menuitem"; text = label; }
        public String getLabel() { return text; }
        public void setLabel(String s) { text = s; }
    }
    public static class Menu extends MenuItem implements MenuContainer {
        public Menu() { this(""); }
        public Menu(String label) { super(label); kind = "menu"; }
        public MenuItem add(MenuItem item) { insertEntry(item, sizeOfMenu()); return item; }
        public void add(String label) { add(new MenuItem(label)); }
        public void insert(MenuItem item, int i) { insertEntry(item, i); }
        public void insert(String label, int i) { insert(new MenuItem(label), i); }
        public void insertSeparator(int i) { insert("-", i); }
        public void addSeparator() { add("-"); }
        public int getItemCount() { return sizeOfMenu(); }
        public MenuItem getItem(int i) { return (MenuItem)entry(i); }
        public void removeAll() { while (sizeOfMenu() > 0) remove(sizeOfMenu() - 1); }
    }
    public static class PopupMenu extends Menu {
        Component origin;
        public PopupMenu() { this(""); }
        public PopupMenu(String label) { super(label); kind = "popup"; }
        public void show(Component invoker, int left, int top) {
            if (owner == null) throw new NullPointerException("popup has no parent");
            Component c = invoker;
            while (c != null && c != owner) c = c.host();
            if (c == null || !invoker.isShowing()) throw new IllegalArgumentException();
            setLocation(left, top);
            positioned = false;
            origin = invoker;
            popup = this;
        }
        Component host() { return origin == null ? owner : origin; }
    }
    public static class CheckboxMenuItem extends MenuItem {
        public CheckboxMenuItem() { this("", false); }
        public CheckboxMenuItem(String label) { this(label, false); }
        public CheckboxMenuItem(String label, boolean v) { super(label); kind = "menucheck"; checked = v; }
        public boolean getState() { return checked; }
        public void setState(boolean v) { checked = v; }
        public Object[] getSelectedObjects() {
            if (!checked) return null;
            return new Object[] {text};
        }
        void handle(int op, String value) {
            if (op == 3 && checked != value.equals("true")) {
                checked = !checked;
                changed(text, checked);
            }
        }
    }
    public static class Dialog extends Window {
        boolean modal;
        public Dialog(Frame owner) { this(owner, "", false); }
        public Dialog(Frame owner, boolean modal) { this(owner, "", modal); }
        public Dialog(Frame owner, String title) { this(owner, title, false); }
        public Dialog(Frame owner, String title, boolean modal) { initDialog(owner, title, modal); }
        public Dialog(Dialog owner) { this(owner, "", false); }
        public Dialog(Dialog owner, String title) { this(owner, title, false); }
        public Dialog(Dialog owner, String title, boolean modal) { initDialog(owner, title, modal); }
        private void initDialog(Window owner, String title, boolean modal) {
            checkDisplay();
            this.owner = owner;
            this.modal = modal;
            text = title;
            kind = "dialog";
            visible = false;
            setLayout(new BorderLayout());
        }
        public String getTitle() { return text; }
        public void setTitle(String title) { text = title; }
        public boolean isModal() { return modal; }
        public void setModal(boolean value) { modal = value; }
        void render() throws Exception { checked = modal; super.render(); }
        void handle(int op, String value) {
            if (op == 7) notifyWindow(201);
        }
        public void setVisible(boolean v) {
            if (v == visible || (v && disconnected)) return;
            if (!v) {
                dialogs.remove(this);
                super.setVisible(false);
                return;
            }
            dialogs.add(this);
            super.setVisible(true);
            // A modal call returns only after the dialog is hidden or disposed.
            if (modal && visible) {
                try { EventQueue.drain(); pump(this); }
                catch (Exception e) { throw new RuntimeException(e); }
            }
        }
    }
    public static class Frame extends Window implements MenuContainer {
        private MenuBar bar;
        public MenuBar getMenuBar() { return bar; }
        public void setMenuBar(MenuBar menu) {
            if (bar != null) bar.owner = null;
            if (menu != null) {
                if (menu.owner != null) ((Frame)menu.owner).setMenuBar(null);
                menu.owner = this;
            }
            bar = menu;
        }
        public void remove(MenuComponent item) {
            if (bar == item) setMenuBar(null);
            else super.remove(item);
        }
        public static Frame[] getFrames() {
            int n = 0;
            for (int i = 1; i <= count; i++) if (nodes[i] instanceof Frame) n++;
            Frame[] result = new Frame[n];
            n = 0;
            for (int i = 1; i <= count; i++) {
                if (nodes[i] instanceof Frame) result[n++] = (Frame)nodes[i];
            }
            return result;
        }
        void handle(int op, String value) {
            if (op == 7) notifyWindow(201);
            if (op == 8) activate(this);
        }
        void render() throws Exception {
            checked = activeFrame == this;
            super.render();
            if (bar != null && visible) bar.render();
        }
        public Frame() { this(""); }
        public Frame(String title) { checkDisplay(); kind = "frame"; text = title; setLayout(new BorderLayout()); visible = false; }
        public void setTitle(String title) { text = title; }
        public String getTitle() { return text; }
    }
    public static class Canvas extends Component {
        public Canvas() { kind = "canvas"; }
    }
    public static class Applet extends Panel {
        public static class AccessibleApplet extends AccessibleAWTPanel {
            public AccessibleApplet(Applet applet) { super(applet); }
            public AccessibleRole getAccessibleRole() { return AccessibleRole.FRAME; }
            public AccessibleStateSet getAccessibleStateSet() {
                AccessibleStateSet states = super.getAccessibleStateSet();
                states.add(AccessibleState.ACTIVE);
                return states;
            }
        }
        public AccessibleContext getAccessibleContext() {
            if (accessibleContext == null) accessibleContext = new AccessibleApplet(this);
            return accessibleContext;
        }
        boolean active;
        public Applet() { checkDisplay(); kind = "applet"; setSize(640, 480); }
        public boolean isActive() { return active; }
        public void init() {}
        public void start() {}
        public void stop() {}
        public void destroy() {}
        public void showStatus(String s) { exchange(("status\t" + s).toCharArray(), null, null); }
    }
    public static class Label extends Component {
        public Label() { this(""); }
        public Label(String s) { checkDisplay(); kind = "label"; text = s; }
        public String getText() { return text; }
        public void setText(String s) { text = s; }
    }
    public interface ActionListener extends java.util.EventListener {
        void actionPerformed(ActionEvent e);
    }
    public static class AWTEvent extends java.util.EventObject {
        private int eventId;
        public AWTEvent(Object source, int id) { super(source); eventId = id; }
        public int getID() { return eventId; }
    }
    public static class ActionEvent extends AWTEvent {
        private String command;
        public ActionEvent(Object source, int id, String cmd) { super(source, id); command = cmd; }
        public String getActionCommand() { return command; }
    }
    public static class ActionComponent extends Component {
        private java.util.ArrayList<ActionListener> listeners = new java.util.ArrayList<ActionListener>();
        private String command;
        public void addActionListener(ActionListener l) { if (l != null) listeners.add(l); }
        public void removeActionListener(ActionListener l) { listeners.remove(l); }
        public void setActionCommand(String s) { command = s; }
        public String getActionCommand() { return command == null ? text : command; }
        void handle(int op, String value) {
            if (op == 1) {
                ActionEvent e = new ActionEvent(this, 1001, getActionCommand());
                for (int i = 0; i < listeners.size(); ++i) listeners.get(i).actionPerformed(e);
            }
        }
    }
    public static class Button extends ActionComponent {
        public Button() { this(""); }
        public Button(String s) { checkDisplay(); kind = "button"; text = s; }
        public String getLabel() { return text; }
        public void setLabel(String s) { text = s; }
    }
    public interface TextListener extends java.util.EventListener {
        void textValueChanged(TextEvent e);
    }
    public static class TextEvent extends AWTEvent {
        public TextEvent(Object source, int id) { super(source, id); }
    }
    public static class TextComponent extends ActionComponent {
        private java.util.ArrayList<TextListener> listeners = new java.util.ArrayList<TextListener>();
        private boolean editable = true;
        int rows, scroll;
        public void addTextListener(TextListener l) { if (l != null) listeners.add(l); }
        public void removeTextListener(TextListener l) { listeners.remove(l); }
        public void setEditable(boolean v) { editable = v; }
        public boolean isEditable() { return editable; }
        public void setText(String s) { text = s == null ? "" : s; }
        public String getText() { return text; }
        public int getColumns() { return columns; }
        public void setColumns(int n) {
            if (n < 0) throw new IllegalArgumentException();
            columns = n;
        }
        void render() throws Exception {
            super.render();
            send("edit\t" + id + "\t" + editable + "\t" + rows + "\t" + scroll);
        }
        void handle(int op, String value) {
            if (op != 2 && op != 1) return;
            if (editable && !text.equals(value)) {
                text = value;
                TextEvent e = new TextEvent(this, 900);
                for (int i = 0; i < listeners.size(); i++) listeners.get(i).textValueChanged(e);
            }
            super.handle(op, value);
        }
    }
    public static class TextField extends TextComponent {
        public TextField() { this("", 0); }
        public TextField(int n) { this("", n); }
        public TextField(String s) { this(s, 0); }
        public TextField(String s, int n) { checkDisplay(); kind = "text"; setText(s); columns = Math.max(0,n); }
    }
    public static class TextArea extends TextComponent {
        public TextArea() { this("", 0, 0); }
        public TextArea(String s) { this(s, 0, 0); }
        public TextArea(int r, int c) { this("", r, c); }
        public TextArea(String s, int r, int c) { this(s, r, c, 0); }
        public TextArea(String s, int r, int c, int bars) {
            checkDisplay(); kind = "area"; setText(s);
            rows = Math.max(0,r); columns = Math.max(0,c);
            scroll = bars >= 0 && bars <= 3 ? bars : 0;
        }
        public int getRows() { return rows; }
        public void setRows(int n) {
            if (n < 0) throw new IllegalArgumentException();
            rows = n;
        }
        public int getScrollbarVisibility() { return scroll; }
        public void append(String s) { text = text + s; }
        public void insert(String s, int pos) { replaceRange(s, pos, pos); }
        public void replaceRange(String s, int start, int end) {
            text = text.substring(0, start) + s + text.substring(end);
        }
    }
    public interface ItemListener extends java.util.EventListener {
        void itemStateChanged(ItemEvent e);
    }
    public interface ItemSelectable {
        Object[] getSelectedObjects();
        void addItemListener(ItemListener l);
        void removeItemListener(ItemListener l);
    }
    public static class ItemEvent extends AWTEvent {
        private Object item;
        private int state;
        public ItemEvent(ItemSelectable source, int id, Object value, int change) {
            super(source, id); item = value; state = change;
        }
        public Object getItem() { return item; }
        public ItemSelectable getItemSelectable() { return (ItemSelectable)getSource(); }
        public int getStateChange() { return state; }
    }
    public static class Selectable extends ActionComponent implements ItemSelectable {
        private java.util.ArrayList<ItemListener> listeners = new java.util.ArrayList<ItemListener>();
        public void addItemListener(ItemListener l) { if (l != null) listeners.add(l); }
        public void removeItemListener(ItemListener l) { listeners.remove(l); }
        public Object[] getSelectedObjects() { return null; }
        void changed(Object item, boolean selected) {
            ItemEvent e = new ItemEvent(this, 701, item, selected ? 1 : 2);
            for (int i = 0; i < listeners.size(); ++i) listeners.get(i).itemStateChanged(e);
        }
    }
    public static class CheckboxGroup {
        private static int next;
        int key = ++next;
        private Checkbox selected;
        public Checkbox getSelectedCheckbox() { return selected; }
        public void setSelectedCheckbox(Checkbox box) {
            if (box != null && box.group != this) return;
            if (selected != null) selected.checked = false;
            selected = box;
            if (box != null) box.checked = true;
        }
    }
    public static class Checkbox extends Selectable {
        CheckboxGroup group;
        public Checkbox() { this("", false); }
        public Checkbox(String s) { this(s, false); }
        public Checkbox(String s, boolean v) { this(s, v, null); }
        public Checkbox(String s, CheckboxGroup g, boolean v) { this(s, v, g); }
        public Checkbox(String s, boolean v, CheckboxGroup g) {
            checkDisplay(); kind = "checkbox"; text = s; group = g; setState(v);
        }
        public String getLabel() { return text; }
        public void setLabel(String s) { text = s; }
        public boolean getState() { return checked; }
        public void setState(boolean v) {
            if (group == null) checked = v;
            else if (v) group.setSelectedCheckbox(this);
            else if (group.getSelectedCheckbox() != this) checked = false;
        }
        public CheckboxGroup getCheckboxGroup() { return group; }
        public void setCheckboxGroup(CheckboxGroup g) {
            if (group == g) return;
            boolean active = checked;
            if (group != null && active) group.setSelectedCheckbox(null);
            group = g;
            setState(active && (g == null || g.getSelectedCheckbox() == null));
        }
        public Object[] getSelectedObjects() {
            if (!checked) return null;
            return new Object[] {text};
        }
        void render() throws Exception {
            columns = group == null ? 0 : group.key;
            super.render();
        }
        void handle(int op, String value) {
            if (op != 3) return;
            boolean old = checked;
            setState(value.equals("true"));
            if (old != checked) changed(text, checked);
        }
    }
    public static class Options extends Selectable {
        private java.util.ArrayList<String> items = new java.util.ArrayList<String>();
        private boolean[] marks = new boolean[0];
        boolean multiple;
        int rows;
        public int getItemCount() { return items.size(); }
        public String getItem(int i) { return items.get(i); }
        public String[] getItems() {
            String[] result = new String[items.size()];
            for (int i = 0; i < result.length; i++) result[i] = getItem(i);
            return result;
        }
        public void add(String s) { addItem(s); }
        public void addItem(String s) { insertItem(s, items.size()); }
        void insertItem(String s, int index) {
            if (s == null && kind.equals("choice")) throw new NullPointerException();
            int old = getSelectedIndex();
            items.add(index, s == null ? "" : s);
            boolean[] next = new boolean[marks.length + 1];
            System.arraycopy(marks, 0, next, 0, index);
            System.arraycopy(marks, index, next, index + 1, marks.length - index);
            marks = next;
            if (kind.equals("choice") && (old < 0 || old >= index)) select(0);
        }
        public void remove(String s) {
            int i = items.indexOf(s);
            if (i < 0) throw new IllegalArgumentException();
            remove(i);
        }
        public void remove(int i) {
            items.remove(i);
            boolean reset = marks[i];
            boolean[] next = new boolean[marks.length - 1];
            System.arraycopy(marks, 0, next, 0, i);
            System.arraycopy(marks, i + 1, next, i, next.length - i);
            marks = next;
            if (reset && marks.length > 0 && kind.equals("choice")) select(0);
        }
        public void removeAll() { items.clear(); marks = new boolean[0]; }
        public boolean isIndexSelected(int i) { return i >= 0 && i < marks.length && marks[i]; }
        public void select(int i) {
            if (i < 0 || i >= marks.length) throw new IllegalArgumentException();
            if (!multiple) marks = new boolean[marks.length];
            marks[i] = true;
        }
        public void deselect(int i) { if (isIndexSelected(i)) marks[i] = false; }
        public int getSelectedIndex() {
            int result = -1;
            for (int i = 0; i < marks.length; i++) {
                if (marks[i]) {
                    if (result >= 0) return -1;
                    result = i;
                }
            }
            return result;
        }
        public String getSelectedItem() {
            int i = getSelectedIndex();
            return i < 0 ? null : getItem(i);
        }
        public int[] getSelectedIndexes() {
            int n = 0;
            for (int i = 0; i < marks.length; i++) if (marks[i]) n++;
            int[] result = new int[n];
            n = 0;
            for (int i = 0; i < marks.length; i++) if (marks[i]) result[n++] = i;
            return result;
        }
        public String[] getSelectedItems() {
            int[] indexes = getSelectedIndexes();
            String[] result = new String[indexes.length];
            for (int i = 0; i < result.length; i++) result[i] = getItem(indexes[i]);
            return result;
        }
        public Object[] getSelectedObjects() { return getSelectedItems(); }
        void render() throws Exception {
            super.render();
            send("options\t" + id + "\t" + rows + "\t" + multiple + "\t" + marks.length);
            for (int i = 0; i < marks.length; i++)
                send("option\t" + id + "\t" + i + "\t" + marks[i] + "\t" + getItem(i));
        }
        void handle(int op, String value) {
            if (op == 1 && kind.equals("list")) {
                text = getSelectedItem();
                super.handle(op, value);
                return;
            }
            if (op != 4) return;
            // A signed one-based index denotes selection or deselection.
            int n = number(value);
            int i = Math.abs(n) - 1;
            if (i < 0 || i >= marks.length || marks[i] == (n > 0)) return;
            if (n > 0) select(i);
            else if (multiple) deselect(i);
            else return;
            if (kind.equals("choice")) changed(getItem(i), true);
            else changed(Integer.valueOf(i), n > 0);
        }
    }
    static int number(String value) {
        try { return Integer.parseInt(value); }
        catch (NumberFormatException invalid) { return 0; }
    }
    public static class Choice extends Options {
        public Choice() { checkDisplay(); kind = "choice"; }
        public void insert(String s, int i) { insertItem(s, Math.min(i, getItemCount())); }
        public void select(String s) {
            for (int i = 0; i < getItemCount(); i++) {
                if (getItem(i).equals(s)) { select(i); return; }
            }
        }
        public Object[] getSelectedObjects() {
            return getSelectedIndex() < 0 ? null : getSelectedItems();
        }
    }
    public static class List extends Options {
        public List() { this(4); }
        public List(int r) { this(r, false); }
        public List(int r, boolean m) {
            checkDisplay(); kind = "list"; rows = r == 0 ? 4 : r; multiple = m;
        }
        public int getRows() { return rows; }
        public void add(String s, int i) { insertItem(s, i < 0 ? getItemCount() : Math.min(i, getItemCount())); }
        public void replaceItem(String s, int i) { remove(i); add(s, i); }
        public boolean isMultipleMode() { return multiple; }
        public void setMultipleMode(boolean m) {
            multiple = m;
            if (!m && getSelectedIndex() < 0) {
                int[] indexes = getSelectedIndexes();
                if (indexes.length > 0) select(indexes[0]);
            }
        }
    }
    public interface AdjustmentListener extends java.util.EventListener {
        void adjustmentValueChanged(AdjustmentEvent e);
    }
    public interface Adjustable {
        int getOrientation();
        int getValue();
        int getMinimum();
        int getMaximum();
        int getVisibleAmount();
        int getBlockIncrement();
        int getUnitIncrement();
        void setValue(int n);
        void setMinimum(int n);
        void setMaximum(int n);
        void setVisibleAmount(int n);
        void setBlockIncrement(int n);
        void setUnitIncrement(int n);
        void addAdjustmentListener(AdjustmentListener l);
        void removeAdjustmentListener(AdjustmentListener l);
    }
    public static class AdjustmentEvent extends AWTEvent {
        private int type, value;
        private boolean adjusting;
        public AdjustmentEvent(Adjustable source, int id, int t, int v) { this(source, id, t, v, false); }
        public AdjustmentEvent(Adjustable source, int id, int t, int v, boolean a) {
            super(source, id); type = t; value = v; adjusting = a;
        }
        public Adjustable getAdjustable() { return (Adjustable)getSource(); }
        public int getValue() { return value; }
        public int getAdjustmentType() { return type; }
        public boolean getValueIsAdjusting() { return adjusting; }
    }
    public static class Scrollbar extends Component implements Adjustable {
        private java.util.ArrayList<AdjustmentListener> listeners = new java.util.ArrayList<AdjustmentListener>();
        private int direction, value, min, max, amount, unit = 1, block = 10;
        public Scrollbar() { this(1); }
        public Scrollbar(int d) { this(d, 0, 10, 0, 100); }
        public Scrollbar(int d, int v, int size, int low, int high) {
            checkDisplay(); kind = "scrollbar"; setOrientation(d); setValues(v, size, low, high);
        }
        public void addAdjustmentListener(AdjustmentListener l) { if (l != null) listeners.add(l); }
        public void removeAdjustmentListener(AdjustmentListener l) { listeners.remove(l); }
        public void setValues(int v, int size, int low, int high) {
            min = Math.min(2147483646, low);
            max = Math.max(min + 1, high);
            if ((long)max - min > 2147483647L) max = min + 2147483647;
            amount = Math.max(1, Math.min(max - min, size));
            value = Math.max(min, Math.min(max - amount, v));
        }
        public int getOrientation() { return direction; }
        public void setOrientation(int d) {
            if (d < 0 || d > 1) throw new IllegalArgumentException();
            direction = d;
        }
        public int getValue() { return value; }
        public int getMinimum() { return min; }
        public int getMaximum() { return max; }
        public int getVisibleAmount() { return amount; }
        public int getUnitIncrement() { return unit; }
        public int getBlockIncrement() { return block; }
        public void setValue(int n) { setValues(n, amount, min, max); }
        public void setMinimum(int n) { setValues(value, amount, n, max); }
        public void setMaximum(int n) {
            int high = Math.max(-2147483647, n);
            setValues(value, amount, Math.min(min, high - 1), high);
        }
        public void setVisibleAmount(int n) { setValues(value, n, min, max); }
        public void setBlockIncrement(int n) { block = Math.max(1, n); }
        public void setUnitIncrement(int n) { unit = Math.max(1, n); }
        void render() throws Exception {
            super.render();
            send("range\t" + id + "\t" + direction + "\t" + min + "\t" + (max - amount) + "\t" + value);
        }
        void handle(int op, String s) {
            if (op != 5) return;
            int old = value;
            setValue(number(s));
            if (old == value) return;
            AdjustmentEvent e = new AdjustmentEvent(this, 601, 5, value);
            for (int i = 0; i < listeners.size(); i++) listeners.get(i).adjustmentValueChanged(e);
        }
    }
}
