package demo;

import java.awt.*;
import java.awt.event.*;

public class BrowserProvider {
    private final Frame frame = new Frame("Panel traversal");
    private final Panel group = new Panel(), pair = new Panel();
    private final Button start = new Button("Start"), a = new Button("A"), b = new Button("B");
    private final Button end = new Button("End"), toggle = new Button("Toggle order");
    private final Label status = new Label("Waiting");
    private int clicks;

    private class Reverse extends FocusTraversalPolicy {
        public Component getDefaultComponent(Container c) { return b; }
        public Component getFirstComponent(Container c) { return b; }
        public Component getLastComponent(Container c) { return a; }
        public Component getComponentAfter(Container c, Component current) { return current == b ? a : null; }
        public Component getComponentBefore(Container c, Component current) { return current == a ? b : null; }
    }

    public static void main(String[] args) { new BrowserProvider().open(); }

    private void open() {
        frame.setLayout(new FlowLayout());
        frame.add(start);
        frame.add(group);
        group.add(pair);
        pair.add(a);
        pair.add(b);
        frame.add(end);
        frame.add(toggle);
        frame.add(status);
        group.setFocusTraversalPolicyProvider(true);
        pair.setFocusTraversalPolicy(new Reverse());
        if (pair.getFocusTraversalPolicy() != null || pair.isFocusTraversalPolicyProvider())
            throw new AssertionError();
        pair.setFocusTraversalPolicyProvider(true);
        toggle.addActionListener(e -> {
            boolean enabled = !pair.isFocusTraversalPolicyProvider();
            pair.setFocusTraversalPolicyProvider(enabled);
            group.setFocusTraversalPolicyProvider(enabled);
            status.setText(enabled ? "Reverse" : "Natural");
            start.requestFocusInWindow();
        });
        checkListeners();
        frame.setSize(640, 180);
        frame.setVisible(true);
        FocusTraversalPolicy policy = frame.getFocusTraversalPolicy();
        if (group.isFocusCycleRoot() || a.getFocusCycleRootAncestor() != frame ||
                group.getFocusTraversalPolicy() != policy || group.isFocusTraversalPolicySet() ||
                policy.getComponentAfter(frame, start) != b || policy.getComponentBefore(frame, end) != a ||
                policy.getComponentAfter(group, a) != null || policy.getComponentBefore(group, b) != null ||
                policy.getComponentAfter(frame, a) != end || policy.getComponentBefore(frame, b) != start)
            throw new AssertionError();
        group.setFocusTraversalPolicyProvider(false);
        pair.setFocusTraversalPolicyProvider(false);
        pair.setFocusCycleRoot(true);
        DefaultFocusTraversalPolicy order = new DefaultFocusTraversalPolicy();
        if (order.getComponentAfter(frame, start) != b || order.getComponentBefore(frame, end) != b)
            throw new AssertionError("nested default");
        order.setImplicitDownCycleTraversal(false);
        if (order.getComponentAfter(frame, start) != end || order.getComponentBefore(frame, end) != start)
            throw new AssertionError("skip nested cycle");
        try {
            order.getComponentBefore(frame, a);
            throw new AssertionError("wrong cycle");
        } catch (IllegalArgumentException expected) {}
        pair.setFocusCycleRoot(false);
        group.setFocusTraversalPolicyProvider(true);
        pair.setFocusTraversalPolicyProvider(true);
        start.requestFocusInWindow();
    }

    private void checkListeners() {
        MouseAdapter once = new MouseAdapter() {
            public void mouseClicked(MouseEvent e) {
                start.removeMouseListener(this);
                clicks++;
            }
        };
        MouseAdapter always = new MouseAdapter() {
            public void mouseClicked(MouseEvent e) { clicks += 10; }
        };
        start.addMouseListener(once);
        start.addMouseListener(always);
        start.addMouseMotionListener(always);
        start.addMouseWheelListener(always);
        MouseListener[] listeners = start.getMouseListeners();
        listeners[0] = null;
        if (start.getMouseListeners()[0] != once || start.getMouseMotionListeners()[0] != always ||
                start.getMouseWheelListeners()[0] != always || start.getKeyListeners().length != 0 ||
                toggle.getActionListeners().length != 1 || frame.getWindowListeners().length != 0 ||
                new Checkbox().getItemListeners().length != 0 || new TextField().getTextListeners().length != 0 ||
                new Scrollbar().getAdjustmentListeners().length != 0)
            throw new AssertionError();
        MouseEvent click = new MouseEvent(start, MouseEvent.MOUSE_CLICKED, 0, 0, 1, 1, 1, false, 1);
        start.dispatchEvent(click);
        start.dispatchEvent(click);
        if (clicks != 21 || start.getMouseListeners().length != 1) throw new AssertionError();
    }
}
