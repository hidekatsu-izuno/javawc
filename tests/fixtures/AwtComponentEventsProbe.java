import java.awt.*;
import java.awt.event.*;

public class AwtComponentEventsProbe {
    static class Legacy extends Component {
        public void show(boolean value) { System.out.println("show " + value); super.show(value); }
        public void show() { System.out.println("show"); super.show(); }
        public void hide() { System.out.println("hide"); super.hide(); }
        public boolean inside(int x, int y) { return x != 1 && super.inside(x, y); }
        public void setBounds(int x, int y, int w, int h) {
            System.out.println("setBounds");
            super.setBounds(x, y, w, h);
        }
        public void reshape(int x, int y, int w, int h) {
            System.out.println("reshape " + x + " " + y + " " + w + " " + h);
            super.reshape(x, y, w, h);
        }
        public void move(int x, int y) { System.out.println("move"); super.move(x, y); }
        public void resize(Dimension d) { System.out.println("resize object"); super.resize(d); }
        public void resize(int w, int h) { System.out.println("resize"); super.resize(w, h); }
    }
    public static void main(String[] args) throws Exception {
        Component old = new Legacy();
        old.setVisible(false);
        System.out.println(old.isVisible());
        old.setVisible(true);
        old.reshape(0, 0, 1, 1);
        old.setLocation(3, 4);
        old.setSize(new Dimension(5, 6));
        System.out.println(old.isVisible() && old.location().x == 3 && old.bounds().y == 4
                && old.size().width == 5 && old.getBounds().height == 6);
        Panel root = new Panel(null);
        root.setBounds(0, 0, 100, 100);
        root.add(old);
        System.out.println(!old.contains(new Point(1, 1)) && old.contains(2, 1)
                && root.getComponentAt(4, 5) == root && root.findComponentAt(new Point(5, 5)) == old);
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
