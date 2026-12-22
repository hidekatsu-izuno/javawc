import java.awt.*;
import java.awt.event.*;

public class AwtComponentEventsProbe {
    public static void main(String[] args) throws Exception {
        java.util.concurrent.CountDownLatch done = new java.util.concurrent.CountDownLatch(4);
        Canvas canvas = new Canvas();
        ComponentAdapter listener = new ComponentAdapter() {
            public void componentResized(ComponentEvent e) { check(e, 101); }
            public void componentMoved(ComponentEvent e) { check(e, 100); }
            public void componentShown(ComponentEvent e) { check(e, 102); }
            public void componentHidden(ComponentEvent e) { check(e, 103); }
            void check(ComponentEvent e, int id) {
                if (e.getComponent() != canvas || e.getID() != id) throw new AssertionError();
                System.out.println(id);
                done.countDown();
            }
        };
        canvas.addComponentListener(null);
        canvas.addComponentListener(listener);
        canvas.addComponentListener(listener);
        System.out.println(canvas.getComponentListeners().length);
        canvas.removeComponentListener(listener);
        ComponentListener[] snapshot = canvas.getComponentListeners();
        snapshot[0] = null;
        System.out.println(canvas.getComponentListeners()[0] == listener);
        canvas.setBounds(new Rectangle(1, 2, 30, 40));
        canvas.setLocation(new Point(1, 2));
        canvas.setSize(new Dimension(30, 40));
        canvas.setVisible(false);
        canvas.setVisible(false);
        canvas.setVisible(true);
        if (!done.await(5, java.util.concurrent.TimeUnit.SECONDS)) throw new AssertionError();
        canvas.removeComponentListener(listener);
        System.out.println(canvas.getComponentListeners().length);
        ComponentEvent e = new ComponentEvent(canvas, 100);
        System.out.println(e.getComponent() == canvas && e.getID() == 100);
    }
}
