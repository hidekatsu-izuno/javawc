import java.awt.*;
import java.awt.event.*;
import java.util.*;

public class AwtKeyStrokeProbe {
    public static void main(String[] args) {
        for (String s : new String[]{"shift TAB", "ctrl pressed A", "shift released F2",
                "typed z", "altGraph typed x", "meta alt ENTER", "button1 SPACE", "control DELETE"}) {
            AWTKeyStroke k = AWTKeyStroke.getAWTKeyStroke(s);
            System.out.println(k + " " + k.getKeyCode() + " " + (int)k.getKeyChar() + " "
                    + k.getModifiers() + " " + k.getKeyEventType() + " " + k.hashCode());
            System.out.println(k == AWTKeyStroke.getAWTKeyStroke(k.toString()));
        }
        for (String s : new String[]{"", "bad", "SHIFT TAB", "typed aa", "X Y", "pressed", "released pressed A"}) {
            try {
                System.out.println(AWTKeyStroke.getAWTKeyStroke(s));
            } catch (IllegalArgumentException expected) {
                System.out.println("invalid");
            }
        }
        Panel parent = new Panel();
        Canvas child = new Canvas();
        parent.add(child);
        AWTKeyStroke enter = AWTKeyStroke.getAWTKeyStroke(KeyEvent.VK_ENTER, 0);
        System.out.println(enter == AWTKeyStroke.getAWTKeyStrokeForEvent(
                new KeyEvent(child, KeyEvent.KEY_PRESSED, 0, 0, KeyEvent.VK_ENTER, '\n')));
        System.out.println(AWTKeyStroke.getAWTKeyStroke('x') == AWTKeyStroke.getAWTKeyStroke(Character.valueOf('x'), 0));
        System.out.println(AWTKeyStroke.getAWTKeyStroke("shift released F2") ==
                AWTKeyStroke.getAWTKeyStroke(KeyEvent.VK_F2, InputEvent.SHIFT_MASK, true));
        KeyboardFocusManager m = KeyboardFocusManager.getCurrentKeyboardFocusManager();
        Set<AWTKeyStroke> back = m.getDefaultFocusTraversalKeys(1);
        System.out.println(back.size() + " " + back.contains(AWTKeyStroke.getAWTKeyStroke("shift TAB")));
        Set<AWTKeyStroke> keys = new HashSet<>();
        keys.add(enter);
        parent.setFocusTraversalKeys(0, keys);
        keys.clear();
        System.out.println(parent.areFocusTraversalKeysSet(0) && !child.areFocusTraversalKeysSet(0)
                && child.getFocusTraversalKeys(0).contains(enter));
        try {
            child.getFocusTraversalKeys(0).clear();
        } catch (UnsupportedOperationException expected) {
            System.out.println("immutable");
        }
        for (AWTKeyStroke k : new AWTKeyStroke[]{enter, AWTKeyStroke.getAWTKeyStroke('x')}) {
            try {
                child.setFocusTraversalKeys(1, Collections.singleton(k));
            } catch (IllegalArgumentException expected) {
                System.out.println("invalid binding");
            }
        }
        child.setFocusTraversalKeys(0, Collections.emptySet());
        System.out.println(child.getFocusTraversalKeys(0).size());
        child.setFocusTraversalKeys(0, null);
        System.out.println(child.getFocusTraversalKeys(0).size());
        parent.setFocusTraversalKeys(0, null);
        System.out.println(child.getFocusTraversalKeys(0).size());
    }
}
