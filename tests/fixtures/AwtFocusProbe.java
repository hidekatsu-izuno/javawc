import java.awt.*;
import java.awt.event.*;

public class AwtFocusProbe {
    static class Limits extends BorderLayout {
        final Dimension limit = new Dimension(160, 75);
        public Dimension maximumLayoutSize(Container c) { return limit; }
        public float getLayoutAlignmentX(Container c) { return .25f; }
        public float getLayoutAlignmentY(Container c) { return .75f; }
    }

    static void sizes(Canvas canvas) {
        System.out.println(canvas.getMaximumSize() + " " + canvas.getAlignmentX() + " " + canvas.getAlignmentY());
        canvas.setMinimumSize(new Dimension(14, 9));
        System.out.println(canvas.isMinimumSizeSet() + " " + canvas.isPreferredSizeSet()
                + " " + canvas.getPreferredSize());
        canvas.setPreferredSize(new Dimension(44, 27));
        canvas.getPreferredSize().width = 0;
        System.out.println(canvas.isPreferredSizeSet() + " " + canvas.getPreferredSize());
        canvas.setPreferredSize(null);
        canvas.setMinimumSize(null);
        Limits layout = new Limits();
        Panel panel = new Panel(layout);
        panel.getMaximumSize().width = 0;
        System.out.println(panel.getMaximumSize() + " " + panel.getAlignmentX() + " " + panel.getAlignmentY());
        panel.setMaximumSize(new Dimension(99, 66));
        panel.getMaximumSize().height = 0;
        System.out.println(panel.isMaximumSizeSet() + " " + panel.getMaximumSize());
        panel.setMaximumSize(null);
        System.out.println(panel.isMaximumSizeSet() + " " + panel.getMaximumSize());
        panel.setLayout(new CardLayout());
        System.out.println(panel.getMaximumSize() + " " + panel.getAlignmentX());
        panel.setLayout(null);
        System.out.println(panel.getMaximumSize() + " " + panel.getAlignmentY());
    }

    public static void main(String[] args) {
        try {
            Frame frame = new Frame();
            frame.setFocusableWindowState(false);
            frame.setAutoRequestFocus(false);
            System.out.println(frame.getFocusableWindowState() || frame.isAutoRequestFocus() || frame.isFocusableWindow());
        } catch (HeadlessException expected) {
            System.out.println("headless frame");
        }
        System.out.println(Window.getWindows().length + " " + Window.getOwnerlessWindows().length
                + " " + Frame.getFrames().length);
        System.out.println(KeyboardFocusManager.getCurrentKeyboardFocusManager().getActiveWindow() == null);
        Toolkit toolkit = Toolkit.getDefaultToolkit();
        System.out.println(toolkit.isAlwaysOnTopSupported());
        for (Window.Type type : Window.Type.values())
            System.out.println(Window.Type.valueOf(type.name()) == type);
        System.out.println(Dialog.DEFAULT_MODALITY_TYPE);
        for (Dialog.ModalityType type : Dialog.ModalityType.values())
            System.out.println(type.name() + " " + toolkit.isModalityTypeSupported(type)
                    + " " + (Dialog.ModalityType.valueOf(type.name()) == type));
        for (Dialog.ModalExclusionType type : Dialog.ModalExclusionType.values())
            System.out.println(type.name() + " " + toolkit.isModalExclusionTypeSupported(type)
                    + " " + (Dialog.ModalExclusionType.valueOf(type.name()) == type));
        try {
            new Dialog((Window)null, "Headless", Dialog.DEFAULT_MODALITY_TYPE);
            throw new AssertionError();
        } catch (HeadlessException expected) { System.out.println("no dialog"); }
        try {
            toolkit.isFrameStateSupported(Frame.NORMAL);
            throw new AssertionError();
        } catch (HeadlessException expected) { System.out.println("no frame states"); }
        try {
            toolkit.getMenuShortcutKeyMask();
            throw new AssertionError();
        } catch (HeadlessException expected) { System.out.println("no menu shortcut mask"); }
        try {
            new Frame((GraphicsConfiguration)null);
            throw new AssertionError();
        } catch (HeadlessException expected) { System.out.println("no configured frame"); }
        WindowFocusListener windowListener = new WindowAdapter() {};
        System.out.println(windowListener instanceof WindowListener);
        Panel root = new Panel(), group = new Panel();
        Canvas first = new Canvas(), last = new Canvas();
        java.beans.PropertyChangeListener tracker = e -> System.out.println(
                (e.getSource() == root) + " " + e.getPropertyName() + " " + e.getNewValue());
        java.beans.PropertyChangeListener named = e -> System.out.println("named " + e.getPropertyName());
        System.out.println(root.getPropertyChangeListeners().length);
        root.addPropertyChangeListener(tracker);
        root.addPropertyChangeListener("foreground", named);
        root.getPropertyChangeListeners("foreground")[0] = null;
        System.out.println(root.getPropertyChangeListeners().length + " "
                + (root.getPropertyChangeListeners("foreground")[0] == named));
        System.out.println(group.getName() + " " + root.getName() + " " + root.getName());
        System.out.println(last.getName() + " " + first.getName());
        root.setName("Top");
        root.setName("Top");
        root.setName(null);
        System.out.println(root.getName() == null);
        Canvas unnamed = new Canvas();
        unnamed.setName(null);
        System.out.println(unnamed.getName() == null && new Container().getName() == null);
        root.setFocusable(false);
        root.setFocusable(false);
        root.setFocusable(true);
        System.out.println(root.getFocusTraversalKeysEnabled());
        root.setFocusTraversalKeysEnabled(false);
        root.setFocusTraversalKeysEnabled(false);
        System.out.println(root.getFocusTraversalKeysEnabled());
        root.setFocusTraversalKeysEnabled(true);
        root.setFocusCycleRoot(true);
        root.setFocusCycleRoot(false);
        root.setFocusTraversalPolicyProvider(true);
        root.setFocusTraversalPolicyProvider(false);
        root.setMaximumSize(new Dimension(100, 80));
        root.setMaximumSize(null);
        sizes(first);
        root.setForeground(Color.RED);
        root.setForeground(Color.RED);
        root.removePropertyChangeListener("foreground", named);
        root.setForeground(Color.BLUE);
        root.setMinimumSize(new Dimension(4, 5));
        root.firePropertyChange("scale", 1.0f, 1.5f);
        root.firePropertyChange("letter", 'a', 'b');
        root.firePropertyChange("count", 1L, 2L);
        root.removePropertyChangeListener(tracker);
        root.setForeground(Color.GREEN);
        System.out.println(root.getPropertyChangeListeners().length);
        root.add(group);
        System.out.println(root.isDisplayable() || group.isDisplayable() || first.isDisplayable());
        try {
            new Window((Frame)null);
            throw new AssertionError();
        } catch (HeadlessException expected) { System.out.println("no window"); }
        try {
            new Dialog((Window)null);
            throw new AssertionError();
        } catch (HeadlessException expected) { System.out.println("no dialog"); }
        System.out.println(new IllegalComponentStateException("state").getMessage());
        javax.accessibility.AccessibleComponent ac = root.getAccessibleContext().getAccessibleComponent();
        ac.setBounds(new Rectangle(1, 2, 100, 50));
        System.out.println(ac.getSize().width == root.getWidth() && ac.getLocation().x == 1);
        System.out.println(ac.isEnabled() && ac.isVisible() && ac.contains(new Point(3, 4)));
        group.add(first);
        group.add(last);
        FocusEvent e = new FocusEvent(first, FocusEvent.FOCUS_LOST, true, last);
        System.out.println(e.getComponent() == first && e.getID() == 1005 &&
                e.isTemporary() && e.getOppositeComponent() == last);
        e = new FocusEvent(last, FocusEvent.FOCUS_GAINED);
        System.out.println(!e.isTemporary() && e.getOppositeComponent() == null);
        FocusAdapter listener = new FocusAdapter() {};
        first.addFocusListener(listener);
        first.getFocusListeners()[0] = null;
        System.out.println(first.getFocusListeners()[0] == listener);
        first.removeFocusListener(listener);
        System.out.println(first.getFocusListeners().length);
        System.out.println(first.isFocusable());
        first.setFocusable(false);
        System.out.println(first.isFocusable());
        first.setFocusable(true);
        first.requestFocus();
        System.out.println(first.requestFocusInWindow() || first.hasFocus() || first.isFocusOwner());
        KeyboardFocusManager manager = KeyboardFocusManager.getCurrentKeyboardFocusManager();
        System.out.println(manager == KeyboardFocusManager.getCurrentKeyboardFocusManager() &&
                manager.getFocusOwner() == null && manager.getFocusedWindow() == null);
        System.out.println(root.getFocusTraversalPolicy() == null);
        System.out.println(first.isFocusCycleRoot(null) && !first.isFocusCycleRoot(group));
        root.setFocusCycleRoot(true);
        System.out.println(root.isFocusCycleRoot(root) && root.isFocusCycleRoot(null)
                && first.isFocusCycleRoot(root) && !first.isFocusCycleRoot(null));
        group.setFocusCycleRoot(true);
        System.out.println(group.isFocusCycleRoot(group) && group.isFocusCycleRoot(root)
                && !first.isFocusCycleRoot(root) && first.isFocusCycleRoot(group));
        java.beans.PropertyChangeListener cycles = change -> System.out.println(change.getPropertyName()
                + " " + (change.getSource() == manager) + " " + (change.getNewValue() == group)
                + " " + (manager.getCurrentFocusCycleRoot() == change.getNewValue()));
        manager.addPropertyChangeListener("currentFocusCycleRoot", cycles);
        System.out.println(manager.getCurrentFocusCycleRoot() == null);
        manager.downFocusCycle(group);
        System.out.println(manager.getCurrentFocusCycleRoot() == group);
        manager.downFocusCycle(group);
        manager.upFocusCycle(first);
        manager.downFocusCycle(null);
        manager.upFocusCycle(null);
        manager.upFocusCycle();
        manager.downFocusCycle();
        System.out.println(manager.getCurrentFocusCycleRoot() == group);
        manager.setGlobalCurrentFocusCycleRoot(root);
        System.out.println(new DefaultKeyboardFocusManager().getCurrentFocusCycleRoot() == root);
        manager.removePropertyChangeListener("currentFocusCycleRoot", cycles);
        manager.setGlobalCurrentFocusCycleRoot(null);
        System.out.println(manager.getPropertyChangeListeners("currentFocusCycleRoot").length);
        group.setFocusCycleRoot(false);
        System.out.println(first.getFocusCycleRootAncestor() == root &&
                root.getFocusTraversalPolicy() == manager.getDefaultFocusTraversalPolicy());
        ContainerOrderFocusTraversalPolicy policy = new ContainerOrderFocusTraversalPolicy();
        try {
            policy.getInitialComponent(null);
            throw new AssertionError();
        } catch (IllegalArgumentException expected) {
            System.out.println(expected.getMessage());
        }
        root.setFocusTraversalPolicy(policy);
        System.out.println(!root.isShowing() && !ac.isShowing() && policy.getFirstComponent(root) == null);
        group.setFocusTraversalPolicyProvider(true);
        System.out.println(group.getFocusTraversalPolicy() == policy && !group.isFocusTraversalPolicySet());
        System.out.println(policy.getImplicitDownCycleTraversal());
        policy.setImplicitDownCycleTraversal(false);
        System.out.println(policy.getImplicitDownCycleTraversal());
        root.setFocusTraversalPolicy(null);
        System.out.println(root.isFocusTraversalPolicySet());
        traversal();
        managerChanges();
    }

    static class TestManager extends DefaultKeyboardFocusManager {
        final Panel owner = new Panel();
        public Component getFocusOwner() { return owner; }
        public void focusNextComponent(Component c) { System.out.println("next " + (c == owner)); }
        public void focusPreviousComponent(Component c) { System.out.println("previous " + (c == owner)); }
    }

    static void managerChanges() {
        KeyboardFocusManager original = KeyboardFocusManager.getCurrentKeyboardFocusManager();
        TestManager next = new TestManager();
        java.beans.PropertyChangeListener changed = event -> System.out.println(
                event.getPropertyName() + " " + (event.getSource() == next)
                + " " + event.getOldValue() + " " + event.getNewValue()
                + " " + (KeyboardFocusManager.getCurrentKeyboardFocusManager() == next));
        original.addPropertyChangeListener("managingFocus", changed);
        next.addPropertyChangeListener("managingFocus", changed);
        KeyboardFocusManager.setCurrentKeyboardFocusManager(next);
        KeyboardFocusManager.setCurrentKeyboardFocusManager(next);
        next.focusNextComponent();
        next.focusPreviousComponent();
        FocusTraversalPolicy previous = next.getDefaultFocusTraversalPolicy();
        FocusTraversalPolicy policy = new ContainerOrderFocusTraversalPolicy();
        next.addPropertyChangeListener("defaultFocusTraversalPolicy", event -> System.out.println(
                event.getPropertyName() + " " + (event.getOldValue() == previous)
                + " " + (event.getNewValue() == next.getDefaultFocusTraversalPolicy())));
        next.setDefaultFocusTraversalPolicy(policy);
        next.setDefaultFocusTraversalPolicy(policy);
        try {
            next.setDefaultFocusTraversalPolicy(null);
            throw new AssertionError();
        } catch (IllegalArgumentException expected) {
            System.out.println(expected.getMessage());
        }
        Panel panel = next.owner;
        for (int direction = 0; direction < 4; direction++) {
            final int id = direction;
            java.util.Set<AWTKeyStroke> keys = java.util.Collections.singleton(
                    AWTKeyStroke.getAWTKeyStroke(KeyEvent.VK_F5 + id, 0));
            java.util.Set<AWTKeyStroke> old = next.getDefaultFocusTraversalKeys(id);
            java.beans.PropertyChangeListener listener = event -> System.out.println(
                    event.getPropertyName() + " " + (event.getOldValue() == old)
                    + " " + (event.getOldValue() == null) + " " + (event.getNewValue() == keys)
                    + " " + panel.areFocusTraversalKeysSet(id)
                    + " " + panel.getFocusTraversalKeys(id).contains(keys.iterator().next()));
            next.addPropertyChangeListener(listener);
            panel.addPropertyChangeListener(listener);
            next.setDefaultFocusTraversalKeys(id, keys);
            panel.setFocusTraversalKeys(id, keys);
            panel.setFocusTraversalKeys(id, keys);
            panel.setFocusTraversalKeys(id, null);
            next.removePropertyChangeListener(listener);
            panel.removePropertyChangeListener(listener);
        }
        KeyboardFocusManager.setCurrentKeyboardFocusManager(null);
        KeyboardFocusManager fresh = KeyboardFocusManager.getCurrentKeyboardFocusManager();
        System.out.println(fresh != original && fresh != next && fresh instanceof DefaultKeyboardFocusManager);
        KeyboardFocusManager.setCurrentKeyboardFocusManager(original);
        original.removePropertyChangeListener("managingFocus", changed);
    }

    static void traversal() {
        Panel root = new Panel(), nested = new Panel();
        Canvas first = new Canvas(), inner = new Canvas(), last = new Canvas();
        root.setFocusCycleRoot(true);
        nested.setFocusCycleRoot(true);
        root.setFocusable(false);
        nested.setFocusable(false);
        first.setFocusable(true);
        inner.setFocusable(true);
        last.setFocusable(true);
        root.add(first);
        root.add(nested);
        nested.add(inner);
        root.add(last);
        DefaultFocusTraversalPolicy policy = new DefaultFocusTraversalPolicy();
        root.setFocusTraversalPolicy(policy);
        root.addNotify();
        try {
            System.out.println(policy.getFirstComponent(root) == first && policy.getLastComponent(root) == last);
            System.out.println(policy.getComponentAfter(root, first) == inner
                    && policy.getComponentBefore(root, last) == inner);
            policy.setImplicitDownCycleTraversal(false);
            System.out.println(policy.getComponentAfter(root, first) == last
                    && policy.getComponentBefore(root, last) == first);
            System.out.println(policy.getComponentBefore(root, first) == last
                    && policy.getComponentAfter(root, last) == first);
            try {
                policy.getComponentAfter(root, inner);
                throw new AssertionError();
            } catch (IllegalArgumentException expected) {
                System.out.println(expected.getMessage());
            }
            ContainerOrderFocusTraversalPolicy custom = new ContainerOrderFocusTraversalPolicy() {
                protected boolean accept(Component c) { return c == last && super.accept(c); }
                public Component getFirstComponent(Container c) { return first; }
            };
            custom.setImplicitDownCycleTraversal(false);
            System.out.println(custom.getDefaultComponent(root) == first && custom.getLastComponent(root) == last);
            last.setEnabled(false);
            System.out.println(custom.getLastComponent(root) == null);
            first.setVisible(false);
            System.out.println(policy.getFirstComponent(root) == null);
            root.setFocusable(true);
            System.out.println(policy.getFirstComponent(root) == root);
        } finally {
            root.removeNotify();
        }
    }
}
