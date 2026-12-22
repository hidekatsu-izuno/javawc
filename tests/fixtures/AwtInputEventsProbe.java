import java.awt.*;
import java.awt.event.*;

public class AwtInputEventsProbe {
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
    public static void main(String[] args) {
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
    }
}
