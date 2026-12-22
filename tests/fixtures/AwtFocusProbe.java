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
        System.out.println(Window.getWindows().length + " " + Window.getOwnerlessWindows().length
                + " " + Frame.getFrames().length);
        System.out.println(KeyboardFocusManager.getCurrentKeyboardFocusManager().getActiveWindow() == null);
        Toolkit toolkit = Toolkit.getDefaultToolkit();
        System.out.println(toolkit.isAlwaysOnTopSupported());
        try {
            toolkit.isFrameStateSupported(Frame.NORMAL);
            throw new AssertionError();
        } catch (HeadlessException expected) { System.out.println("no frame states"); }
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
        root.setFocusCycleRoot(true);
        System.out.println(first.getFocusCycleRootAncestor() == root &&
                root.getFocusTraversalPolicy() == manager.getDefaultFocusTraversalPolicy());
        ContainerOrderFocusTraversalPolicy policy = new ContainerOrderFocusTraversalPolicy();
        root.setFocusTraversalPolicy(policy);
        System.out.println(!root.isShowing() && !ac.isShowing() && policy.getFirstComponent(root) == null);
        group.setFocusTraversalPolicyProvider(true);
        System.out.println(group.getFocusTraversalPolicy() == policy && !group.isFocusTraversalPolicySet());
        System.out.println(policy.getImplicitDownCycleTraversal());
        policy.setImplicitDownCycleTraversal(false);
        System.out.println(policy.getImplicitDownCycleTraversal());
        root.setFocusTraversalPolicy(null);
        System.out.println(root.isFocusTraversalPolicySet());
    }
}
