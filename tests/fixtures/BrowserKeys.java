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
        KeyboardFocusManager manager = KeyboardFocusManager.getCurrentKeyboardFocusManager();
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
        reset.addActionListener(e -> {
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
