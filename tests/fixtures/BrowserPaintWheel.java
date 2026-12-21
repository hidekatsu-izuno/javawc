package demo;

import java.awt.*;
import java.awt.event.*;
import java.awt.geom.AffineTransform;
import java.awt.image.*;

public class BrowserPaintWheel {
    private int badge = 1; // 1=red, 2=blue, 0=transparent
    private int wheelCount;
    private int stage;
    private final Label status = new Label("Waiting");

    private static BufferedImage swatch;

    // Exercise the same compiled entry, raster and font APIs in run and serve.
    public static void main(String[] args) {
        Canvas target = new Canvas();
        Toolkit toolkit = Toolkit.getDefaultToolkit();
        Font font = new Font("Dialog", Font.PLAIN, 14);
        if (target.getToolkit() != toolkit || target.getFontMetrics(font).stringWidth("Test") <= 0)
            throw new AssertionError();
        swatch = new BufferedImage(9, 2, BufferedImage.TYPE_INT_ARGB);
        float[] stops = {0, .5f, 1};
        Color[] colors = {Color.RED, Color.GREEN, Color.BLUE};
        sample(new LinearGradientPaint(0, 0, 8, 0, stops, colors,
                MultipleGradientPaint.CycleMethod.REFLECT), 0);
        sample(new RadialGradientPaint(4, 0, 4, stops, colors), 1);
        MediaTracker tracker = new MediaTracker(target);
        tracker.addImage(swatch, 1);
        if (!tracker.checkAll(true) || tracker.isErrorAny() ||
                swatch.getRGB(4, 0) != Color.GREEN.getRGB() ||
                swatch.getRGB(4, 1) != Color.RED.getRGB()) throw new AssertionError();
        if (GraphicsEnvironment.isHeadless()) {
            try {
                toolkit.getScreenSize();
                throw new AssertionError();
            } catch (HeadlessException expected) {
                System.out.println("headless swatch");
            }
            return;
        }
        if (toolkit.getScreenResolution() != 96 || toolkit.getColorModel() != ColorModel.getRGBdefault())
            throw new AssertionError();
        new BrowserPaintWheel().open();
    }

    private static void sample(MultipleGradientPaint paint, int y) {
        Rectangle region = new Rectangle(9, 1);
        PaintContext ctx = paint.createContext(ColorModel.getRGBdefault(), region, region,
                new AffineTransform(), new RenderingHints(RenderingHints.KEY_RENDERING,
                RenderingHints.VALUE_RENDER_DEFAULT));
        Raster tile = ctx.getRaster(0, 0, 9, 1);
        for (int x = 0; x < 9; x++)
            swatch.setRGB(x, y, ctx.getColorModel().getRGB(tile.getDataElements(x, 0, null)));
        ctx.dispose();
    }

    private void open() {
        Frame frame = new Frame("Paint and wheel");
        frame.setLayout(new BorderLayout(4, 4));
        Canvas board = new Canvas() {
            public void paint(Graphics g) {
                if (!(g instanceof Graphics2D) || g.getFont() != getFont()) throw new AssertionError();
                g.setColor(new Color(240, 240, 240));
                if (badge == 0) {
                    // Paint around (20, 20, 30, 30) so the cleared region stays transparent.
                    g.fillRect(0, 0, 200, 20);
                    g.fillRect(0, 50, 200, 70);
                    g.fillRect(0, 20, 20, 30);
                    g.fillRect(50, 20, 150, 30);
                } else {
                    g.fillRect(0, 0, 200, 120);
                    g.setColor(badge == 1 ? Color.red : Color.blue);
                    g.fillRect(20, 20, 30, 30);
                }
                g.drawImage(swatch, 10, 100, null);
                if (stage > 0) {
                    g.setColor(Color.red);
                    g.fillRect(110, 20, 10, 10);
                    if (stage == 1) {
                        stage = 2;
                        repaint(100L, 135, 20, 10, 10);
                    } else {
                        g.setColor(Color.blue);
                        g.fillRect(135, 20, 10, 10);
                    }
                }
                if (wheelCount > 0) {
                    g.setColor(new Color(0, 180, 0));
                    g.fillRect(80, 20, 20, 20);
                }
            }
        };
        board.setSize(200, 120);
        board.getAccessibleContext().setAccessibleName("Board");
        board.getAccessibleContext().setAccessibleDescription("Patch\tcanvas\nboard");
        board.setFont(new Font("SansSerif\t;color:red\n", Font.PLAIN, 14));
        board.addMouseWheelListener(e -> {
            if (e.getComponent() != board || e.getID() != MouseEvent.MOUSE_WHEEL ||
                    e.getPoint().x != e.getX() || e.getPoint().y != e.getY()) throw new AssertionError();
            wheelCount++;
            status.setText("Wheel " + e.getWheelRotation() + " units " + e.getUnitsToScroll()
                    + " type " + e.getScrollType() + " at " + e.getX() + "," + e.getY()
                    + " precise " + e.getPreciseWheelRotation());
            board.repaint(80, 20, 20, 20);
        });

        Panel bar = new Panel(new FlowLayout());
        Button toggle = new Button("Toggle");
        toggle.addActionListener(e -> {
            badge = badge == 1 ? 2 : 1;
            status.setText("Badge " + badge);
            board.repaint();
        });
        Button clear = new Button("Clear");
        clear.addActionListener(e -> {
            badge = 0;
            status.setText("Cleared");
            board.repaint(20, 20, 30, 30);
        });
        Button noop = new Button("Noop");
        noop.addActionListener(e -> {
            status.setText("Noop");
            board.repaint();
        });
        bar.add(toggle);
        bar.add(clear);
        bar.add(noop);

        Panel holder = new Panel();
        holder.add(board);
        Button detach = new Button("Detach");
        detach.addActionListener(e -> {
            frame.remove(holder);
            status.setText("Detached");
        });
        Button attach = new Button("Attach");
        attach.addActionListener(e -> {
            frame.add(holder, BorderLayout.CENTER);
            status.setText("Attached");
        });
        bar.add(detach);
        bar.add(attach);
        Button timer = new Button("Timer");
        timer.addActionListener(e -> {
            stage = 1;
            Dimension screen = board.getToolkit().getScreenSize();
            status.setText("Scheduled " + screen.width + "x" + screen.height);
            board.repaint(Long.MAX_VALUE);
            board.repaint(200L);
        });
        bar.add(timer);
        frame.add(holder, BorderLayout.CENTER);
        frame.add(bar, BorderLayout.NORTH);
        frame.add(status, BorderLayout.SOUTH);
        frame.setSize(560, 260);
        frame.setVisible(true);
    }
}
