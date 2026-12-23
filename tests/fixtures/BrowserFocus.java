package demo;

import java.awt.*;
import java.awt.event.*;

public class BrowserFocus extends ContainerAdapter implements FocusListener {
    private final Frame frame = new Frame("Focus and containers");
    private final Panel left = new Panel(), right = new Panel();
    private final TextField first = field("First"), skip = field("Skip"), last = field("Last");
    private final Button move = new Button("Move");
    private final Label status = new Label("Waiting");
    private String changes = "";
    private boolean leftFirst;

    // Keep the logical order even when First moves behind Last in the DOM.
    private class FieldOrder extends FocusTraversalPolicy {
        public Component getFirstComponent(Container root) { return first; }
        public Component getLastComponent(Container root) { return move; }
        public Component getDefaultComponent(Container root) { return first; }
        public Component getComponentAfter(Container root, Component c) {
            return c == first ? last : c == last ? move : first;
        }
        public Component getComponentBefore(Container root, Component c) {
            return c == first ? move : c == move ? last : first;
        }
    }

    private TextField field(String name) {
        TextField field = new TextField(name, 7);
        field.getAccessibleContext().setAccessibleName(name);
        return field;
    }

    public static void main(String[] args) { new BrowserFocus().open(); }

    private void palette(String command) {
        Dialog dialog = new Dialog(frame, command, false);
        Button done = new Button("Done");
        dialog.add(done);
        dialog.setBounds(20, 260, 180, 100);
        done.addActionListener(e -> {
            if (dialog.getFocusOwner() != done) throw new AssertionError("palette owner");
            if (command.equals("disable")) dialog.setFocusableWindowState(false);
            else if (command.equals("hide")) dialog.setVisible(false);
            else {
                if (command.equals("override")) first.requestFocus();
                dialog.dispose();
            }
        });
        dialog.setVisible(true);
        done.requestFocus();
    }

    private void open() {
        if (!frame.getFocusableWindowState() || !frame.isFocusableWindow() || !frame.isAutoRequestFocus())
            throw new AssertionError("window defaults");
        if (frame.getMostRecentFocusOwner() != frame) throw new AssertionError("empty frame");
        frame.setAutoRequestFocus(false);
        if (frame.isAutoRequestFocus() || !frame.isFocusableWindow()) throw new AssertionError();
        int[] changesToState = {0};
        frame.addPropertyChangeListener("focusableWindowState", e -> changesToState[0]++);
        frame.setLayout(new FlowLayout());
        frame.add(left);
        frame.add(right);
        frame.add(move);
        frame.add(status);
        left.add(skip);
        left.add(last);
        skip.setFocusable(false);
        first.addFocusListener(this);
        last.addFocusListener(this);
        left.addContainerListener(this);
        right.addContainerListener(this);
        left.add(first, 0);
        if (!changes.equals("+L") || !frame.isAncestorOf(first)) throw new AssertionError();
        ContainerListener[] listeners = left.getContainerListeners();
        listeners[0] = null;
        if (left.getContainerListeners()[0] != this || first.getFocusListeners()[0] != this)
            throw new AssertionError();
        first.addActionListener(e -> first.transferFocusBackward());
        last.addActionListener(e -> {
            String command = last.getText();
            if (command.equals("hide") || command.equals("dispose")
                    || command.equals("disable") || command.equals("override")) palette(command);
            else KeyboardFocusManager.getCurrentKeyboardFocusManager().focusNextComponent();
        });
        move.addActionListener(e -> {
            if (frame.getFocusOwner() != move) throw new AssertionError();
            if (frame.isFocusTraversalPolicySet()) {
                frame.setFocusTraversalPolicy(null);
                frame.transferFocusDownCycle();
                return;
            }
            right.add(first);
            if (!changes.equals("+L-L+R")) throw new AssertionError();
            right.removeAll();
            right.removeContainerListener(this);
            right.add(first);
            status.setText(changes);
            frame.setFocusTraversalPolicy(new FieldOrder());
            frame.transferFocusDownCycle();
        });
        frame.setSize(640, 200);
        frame.setVisible(true);
        frame.setFocusableWindowState(false);
        frame.setFocusableWindowState(false);
        if (frame.isFocusableWindow() || frame.getMostRecentFocusOwner() != null || first.requestFocusInWindow() || !first.isFocusable())
            throw new AssertionError("blocked window");
        frame.setFocusableWindowState(true);
        if (changesToState[0] != 2) throw new AssertionError("window property");
        FocusTraversalPolicy policy = frame.getFocusTraversalPolicy();
        if (!frame.isFocusCycleRoot() || first.getFocusCycleRootAncestor() != frame ||
                policy.getFirstComponent(frame) != first || policy.getLastComponent(frame) != move ||
                policy.getComponentAfter(frame, first) != last || policy.getComponentBefore(frame, first) != move)
            throw new AssertionError();
        if (frame.getMostRecentFocusOwner() != first || skip.isFocusable() || skip.requestFocusInWindow() || !first.requestFocusInWindow())
            throw new AssertionError();
    }

    public void componentAdded(ContainerEvent e) { record(e, true); }
    public void componentRemoved(ContainerEvent e) { record(e, false); }

    private void record(ContainerEvent e, boolean added) {
        if (e.getChild() != first || e.getID() != (added ? ContainerEvent.COMPONENT_ADDED : ContainerEvent.COMPONENT_REMOVED)
                || e.getContainer() != e.getSource() || first.getParent() != (added ? e.getContainer() : null))
            throw new AssertionError();
        changes += (added ? "+" : "-") + (e.getContainer() == left ? "L" : "R");
    }

    public void focusLost(FocusEvent e) {
        if (e.getComponent().hasFocus() || frame.getMostRecentFocusOwner() != e.getComponent()) throw new AssertionError();
        if (e.getComponent() == first) leftFirst = e.getOppositeComponent() == last;
    }

    public void focusGained(FocusEvent e) {
        KeyboardFocusManager manager = KeyboardFocusManager.getCurrentKeyboardFocusManager();
        if (!e.getComponent().isFocusOwner() || frame.getFocusOwner() != e.getComponent()
                || manager.getFocusOwner() != e.getComponent() || manager.getFocusedWindow() != frame)
            throw new AssertionError();
        if (e.getComponent() == last)
            status.setText(leftFirst && e.getOppositeComponent() == first ? "First to Last" : "Last");
        else status.setText("First " + changes);
    }
}
