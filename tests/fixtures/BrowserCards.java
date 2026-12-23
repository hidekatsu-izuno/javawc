package demo;

import java.awt.*;
import java.awt.image.BufferedImage;

public class BrowserCards {
    static class Document extends Panel {
        boolean fail;
        public void printAll(Graphics g) {
            if (fail) throw new IllegalStateException("print failed");
            g.setColor(Color.RED);
            g.fillRect(0, 0, 100, 100);
            g.setColor(Color.BLUE);
            g.fillRect(18, 25, 2, 2);
        }
    }

    static void checkPrinting() {
        ScrollPane pane = new ScrollPane(ScrollPane.SCROLLBARS_NEVER) {
            public Insets getInsets() { return new Insets(2, 3, 4, 5); }
        };
        pane.setSize(30, 24);
        pane.printComponents(null);
        Document document = new Document();
        document.setPreferredSize(new Dimension(60, 70));
        pane.add(document);
        pane.doLayout();
        pane.getHAdjustable().addAdjustmentListener(e -> {
            if (document.getX() != -e.getValue()) throw new AssertionError("horizontal event");
        });
        pane.getVAdjustable().addAdjustmentListener(e -> {
            if (document.getY() != -e.getValue()) throw new AssertionError("vertical event");
        });
        pane.setScrollPosition(new Point(10, 16));
        if (!document.getBounds().equals(new Rectangle(-10, -16, 60, 70)) ||
                !pane.getViewportSize().equals(new Dimension(22, 18)))
            throw new AssertionError("initial geometry " + document.getBounds());
        BufferedImage image = new BufferedImage(32, 28, BufferedImage.TYPE_INT_ARGB);
        Graphics g = image.getGraphics();
        g.setColor(Color.GREEN);
        Rectangle clip = new Rectangle(5, 1, 25, 22);
        g.setClip(clip);
        document.fail = true;
        try { pane.printComponents(g); throw new AssertionError(); }
        catch (IllegalStateException expected) {}
        document.fail = false;
        pane.printComponents(g);
        if (!clip.equals(g.getClipBounds()) || !Color.GREEN.equals(g.getColor()))
            throw new AssertionError("changed original graphics");
        g.dispose();
        for (int y = 0; y < 28; y++) for (int x = 0; x < 32; x++) {
            int color = x >= 5 && x < 25 && y >= 2 && y < 20 ? Color.RED.getRGB() : 0;
            if (x >= 8 && x < 10 && y >= 9 && y < 11) color = Color.BLUE.getRGB();
            if (image.getRGB(x, y) != color) throw new AssertionError("print " + x + "," + y);
        }
        pane.setScrollPosition(200, 200);
        if (!document.getLocation().equals(new Point(-38, -52))) throw new AssertionError("clamp");
        document.setPreferredSize(new Dimension(8, 9));
        pane.doLayout();
        if (!document.getBounds().equals(new Rectangle(0, 0, 22, 18)) ||
                !document.getPreferredSize().equals(new Dimension(8, 9)) ||
                !pane.getScrollPosition().equals(new Point(0, 0)))
            throw new AssertionError("shrink");
    }

    public static void main(String[] args) {
        checkPrinting();
        Frame frame = new Frame("Pages");
        CardLayout layout = new CardLayout(4, 4);
        Panel cards = new Panel(layout);
        Label state = new Label("Waiting");
        Button next = new Button("Next");
        Button back = new Button("Back");
        Button jump = new Button("Jump");
        ScrollPane pane = new ScrollPane(ScrollPane.SCROLLBARS_AS_NEEDED) {
            public void paint(Graphics g) {
                super.paint(g);
                g.setColor(Color.BLUE);
                g.fillRect(12, 14, 6, 6);
            }
        };
        if (!pane.getViewportSize().equals(new Dimension(100, 100))) throw new AssertionError();
        try { pane.getScrollPosition(); throw new AssertionError(); }
        catch (NullPointerException expected) {}
        try { pane.setScrollPosition(0, 0); throw new AssertionError(); }
        catch (NullPointerException expected) {}
        try { pane.setLayout(null); throw new AssertionError(); }
        catch (AWTError expected) {}
        try { pane.getVAdjustable().setMaximum(20); throw new AssertionError(); }
        catch (AWTError expected) {}
        pane.getAccessibleContext().setAccessibleName("Document");
        pane.setSize(260, 110);
        Panel content = new Panel();
        content.setPreferredSize(new Dimension(520, 600));
        content.add(new Label("Page two"));
        Panel placeholder = new Panel();
        pane.add(placeholder);
        pane.add(content);
        ScrollPaneAdjustable axis = (ScrollPaneAdjustable)pane.getHAdjustable();
        int[] changes = {0};
        java.awt.event.AdjustmentListener watch = e -> {
            if (e.getValueIsAdjusting() != axis.getValueIsAdjusting() ||
                    e.getValue() != axis.getValue()) throw new AssertionError();
            changes[0]++;
        };
        axis.addAdjustmentListener(watch);
        if (axis.getAdjustmentListeners().length == 0) throw new AssertionError();
        axis.setValueIsAdjusting(true);
        axis.setValueIsAdjusting(true);
        axis.setValueIsAdjusting(false);
        axis.removeAdjustmentListener(watch);
        if (changes[0] != 2) throw new AssertionError("adjustment state");
        if (pane.getComponentCount() != 1 || placeholder.getParent() != null)
            throw new AssertionError();
        if (pane.getScrollbarDisplayPolicy() != ScrollPane.SCROLLBARS_AS_NEEDED ||
                pane.getHAdjustable().getOrientation() != Adjustable.HORIZONTAL ||
                pane.getVAdjustable().getOrientation() != Adjustable.VERTICAL ||
                !pane.isWheelScrollingEnabled()) throw new AssertionError();
        pane.getVAdjustable().setUnitIncrement(7);
        pane.getVAdjustable().setBlockIncrement(41);
        if (pane.getVAdjustable().getUnitIncrement() != 7 || pane.getVAdjustable().getBlockIncrement() != 41)
            throw new AssertionError();
        pane.getVAdjustable().addAdjustmentListener(e -> {
            if (e.getAdjustable() != pane.getVAdjustable() || e.getID() != java.awt.event.AdjustmentEvent.ADJUSTMENT_VALUE_CHANGED ||
                    e.getValue() != pane.getScrollPosition().y || e.getValue() != pane.getVAdjustable().getValue())
                throw new AssertionError();
            state.setText("Scroll " + e.getValue());
        });
        next.addActionListener(e -> {
            Point p = next.getLocation();
            p.x += cards.getX() + next.getWidth() / 2;
            p.y += cards.getY() + next.getHeight() / 2;
            if (next.getWidth() <= 0 || frame.getComponentAt(p) != cards ||
                    frame.findComponentAt(p) != next || frame.findComponentAt(-1, 0) != null)
                throw new AssertionError();
            layout.next(cards);
            if (cards.findComponentAt(next.getX(), next.getY()) == next) throw new AssertionError();
            state.setText("Second");
        });
        back.addActionListener(e -> {
            layout.previous(cards);
            state.setText("First");
        });
        jump.addActionListener(e -> {
            layout.show(cards, "document");
            pane.setScrollPosition(12, 180);
            if (!content.getLocation().equals(new Point(-12, -180)))
                throw new AssertionError("scroll location before measurement");
        });
        cards.add(next, "start");
        cards.add(pane, "document");
        Panel controls = new Panel();
        controls.add(back);
        controls.add(jump);
        Button position = new Button("Position");
        position.addActionListener(e -> {
            Point p = content.getLocationOnScreen();
            Dimension size = pane.getViewportSize();
            Adjustable h = pane.getHAdjustable(), v = pane.getVAdjustable();
            if (size.width != h.getVisibleAmount() || size.height != v.getVisibleAmount() ||
                    h.getMinimum() != 0 || v.getMinimum() != 0 || changes[0] != 2)
                throw new AssertionError("viewport");
            Graphics g = pane.getGraphics();
            g.setColor(Color.RED);
            g.fillRect(21, 14, 6, 6);
            g.dispose();
            state.setText("At " + p.x + "," + p.y);
            frame.setTitle("Pages " + size.width + "x" + size.height
                    + " " + h.getMaximum() + "x" + v.getMaximum() + " "
                    + pane.getVScrollbarWidth() + "x" + pane.getHScrollbarHeight());
        });
        controls.add(position);
        controls.add(state);
        frame.add(cards, BorderLayout.CENTER);
        frame.add(controls, BorderLayout.SOUTH);
        frame.setSize(360, 220);
        frame.setVisible(true);
    }
}
