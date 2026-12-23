package demo;

import java.awt.*;
import java.awt.event.*;
import java.util.Collections;
import java.util.HashSet;
import java.util.Set;

public class BrowserKeys {
    private static final int FORWARD = KeyboardFocusManager.FORWARD_TRAVERSAL_KEYS;
    private static final int BACKWARD = KeyboardFocusManager.BACKWARD_TRAVERSAL_KEYS;
    private final Frame frame = new Frame("Traversal keys");
    private final TextField first = new TextField(10), second = new TextField(10);
    private final Label status = new Label("Waiting");
    private int actions;

    private class Manager extends DefaultKeyboardFocusManager {
        int forwards, backwards;
        public void focusNextComponent(Component c) {
            if (c != first) throw new AssertionError("forward source");
            forwards++;
            super.focusNextComponent(c);
        }
        public void focusPreviousComponent(Component c) {
            if (c != second) throw new AssertionError("backward source");
            backwards++;
            super.focusPreviousComponent(c);
        }
    }

    public static void main(String[] args) { new BrowserKeys().open(); }

    private void open() {
        Panel panel = new Panel();
        first.getAccessibleContext().setAccessibleName("First");
        second.getAccessibleContext().setAccessibleName("Second");
        first.addActionListener(e -> status.setText("Submit " + ++actions));
        panel.add(first);
        panel.add(second);
        Button reset = new Button("Reset");
        frame.setLayout(new FlowLayout());
        frame.add(panel);
        frame.add(reset);
        frame.add(status);
        Manager manager = new Manager();
        KeyboardFocusManager.setCurrentKeyboardFocusManager(manager);
        manager.addKeyEventDispatcher(new KeyEventDispatcher() {
            public boolean dispatchKeyEvent(KeyEvent event) {
                if (event.getID() != KeyEvent.KEY_PRESSED || event.getKeyCode() != KeyEvent.VK_F3)
                    return false;
                manager.removeKeyEventDispatcher(this);
                status.setText("Blocked F3");
                return true;
            }
        });
        manager.addKeyEventDispatcher(event -> {
            if (event.getID() != KeyEvent.KEY_PRESSED || event.getKeyCode() != KeyEvent.VK_ENTER
                    || !event.isControlDown()) return false;
            status.setText("Stopped Enter");
            return true;
        });
        manager.addKeyEventPostProcessor(event -> {
            if (event.getID() == KeyEvent.KEY_PRESSED && event.getKeyCode() == KeyEvent.VK_ENTER
                    && event.isAltDown()) {
                event.consume();
                status.setText("Post Enter");
            }
            if (event.getID() == KeyEvent.KEY_PRESSED && event.getKeyCode() == KeyEvent.VK_F3
                    && !event.isConsumed()) throw new AssertionError("unconsumed traversal");
            if (event.getID() == KeyEvent.KEY_PRESSED && event.getKeyCode() == KeyEvent.VK_F7)
                status.setText("Post F7");
            return false;
        });
        Set<AWTKeyStroke> original = manager.getDefaultFocusTraversalKeys(BACKWARD);
        AWTKeyStroke tab = AWTKeyStroke.getAWTKeyStroke(KeyEvent.VK_TAB, 0);
        AWTKeyStroke enter = AWTKeyStroke.getAWTKeyStroke("pressed ENTER");
        AWTKeyStroke back = AWTKeyStroke.getAWTKeyStroke("shift released F2");
        if (!first.getFocusTraversalKeys(FORWARD).contains(tab) ||
                !original.contains(AWTKeyStroke.getAWTKeyStroke("shift TAB")) ||
                back != AWTKeyStroke.getAWTKeyStroke(KeyEvent.VK_F2, InputEvent.SHIFT_DOWN_MASK, true) ||
                !back.toString().equals("shift released F2") || back.getKeyEventType() != KeyEvent.KEY_RELEASED ||
                AWTKeyStroke.getAWTKeyStrokeForEvent(new KeyEvent(first, KeyEvent.KEY_PRESSED, 0, 0,
                        KeyEvent.VK_ENTER, '\n')) != enter) throw new AssertionError();
        manager.setDefaultFocusTraversalKeys(BACKWARD, Collections.singleton(back));
        Set<AWTKeyStroke> keys = new HashSet<>();
        keys.add(enter);
        panel.setFocusTraversalKeys(FORWARD, keys);
        keys.clear();
        if (!panel.areFocusTraversalKeysSet(FORWARD) || first.areFocusTraversalKeysSet(FORWARD) ||
                !first.getFocusTraversalKeys(FORWARD).contains(enter)) throw new AssertionError();
        try {
            first.getFocusTraversalKeys(FORWARD).clear();
            throw new AssertionError();
        } catch (UnsupportedOperationException expected) {}
        try {
            first.setFocusTraversalKeys(BACKWARD, Collections.singleton(enter));
            throw new AssertionError();
        } catch (IllegalArgumentException expected) {}
        try {
            first.setFocusTraversalKeys(FORWARD, Collections.singleton(AWTKeyStroke.getAWTKeyStroke('x')));
            throw new AssertionError();
        } catch (IllegalArgumentException expected) {}
        second.setFocusTraversalKeys(FORWARD, Collections.emptySet());
        frame.addPropertyChangeListener("focusCycleRoot", e -> {
            throw new AssertionError("a window always remains a focus cycle root");
        });
        frame.setFocusCycleRoot(true);
        frame.setFocusCycleRoot(false);
        if (!frame.isFocusCycleRoot(frame) || !first.isFocusCycleRoot(frame))
            throw new AssertionError("window cycle");
        first.addKeyListener(new KeyAdapter() {
            public void keyPressed(KeyEvent event) {
                if (event.getKeyCode() == KeyEvent.VK_ENTER && event.isShiftDown()) {
                    event.consume();
                    status.setText("Consumed Enter");
                }
                if (event.getKeyCode() == KeyEvent.VK_TAB && !first.getFocusTraversalKeysEnabled())
                    status.setText("Tab delivered");
            }
        });
        Button toggle = new Button("Toggle");
        toggle.addActionListener(e -> {
            first.setFocusTraversalKeysEnabled(!first.getFocusTraversalKeysEnabled());
            if (!first.getFocusTraversalKeys(FORWARD).contains(enter)
                    || !second.getFocusTraversalKeysEnabled()) throw new AssertionError("key state");
            status.setText(first.getFocusTraversalKeysEnabled() ? "Traversal on" : "Traversal off");
            first.requestFocusInWindow();
        });
        frame.add(toggle);
        panel.setFocusCycleRoot(true);
        panel.setFocusable(true);
        panel.setFocusTraversalPolicy(new DefaultFocusTraversalPolicy() {
            protected boolean accept(Component c) {
                return c instanceof TextField && super.accept(c);
            }
        });
        panel.setFocusTraversalKeys(KeyboardFocusManager.UP_CYCLE_TRAVERSAL_KEYS,
                Collections.singleton(AWTKeyStroke.getAWTKeyStroke("pressed F3")));
        panel.setFocusTraversalKeys(KeyboardFocusManager.DOWN_CYCLE_TRAVERSAL_KEYS,
                Collections.singleton(AWTKeyStroke.getAWTKeyStroke("pressed F4")));
        panel.addFocusListener(new FocusAdapter() {
            public void focusGained(FocusEvent event) {
                if (manager.getCurrentFocusCycleRoot() != frame) throw new AssertionError("outer cycle");
                status.setText("Outer cycle");
            }
        });
        first.addFocusListener(new FocusAdapter() {
            public void focusGained(FocusEvent event) {
                if (manager.getCurrentFocusCycleRoot() != panel) throw new AssertionError("inner cycle");
                if (status.getText().equals("Outer cycle")) status.setText("Inner cycle");
            }
        });
        reset.addActionListener(e -> {
            if (manager.forwards != 1 || manager.backwards != 1)
                throw new AssertionError("custom manager");
            KeyboardFocusManager.setCurrentKeyboardFocusManager(null);
            second.setFocusTraversalKeys(FORWARD, null);
            panel.setFocusTraversalKeys(FORWARD, null);
            manager.setDefaultFocusTraversalKeys(BACKWARD, original);
            if (!second.getFocusTraversalKeys(FORWARD).contains(tab)) throw new AssertionError();
            status.setText("Reset " + actions);
            first.requestFocusInWindow();
        });
        frame.setSize(540, 160);
        frame.setVisible(true);
        first.requestFocusInWindow();
    }
}
