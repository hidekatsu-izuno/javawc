package demo;

import java.awt.*;
import java.awt.event.*;

public class BrowserPaintWheel {
    private int badge = 1; // 1=red, 2=blue, 0=transparent
    private int wheelCount;
    private final Label status = new Label("Waiting");

    public static void main(String[] args) { new BrowserPaintWheel().open(); }

    private void open() {
        Frame frame = new Frame("Paint and wheel");
        frame.setLayout(new BorderLayout(4, 4));
        Canvas board = new Canvas() {
            public void paint(Graphics g) {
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
            wheelCount++;
            status.setText("Wheel " + e.getWheelRotation() + " units " + e.getUnitsToScroll()
                    + " type " + e.getScrollType() + " at " + e.getX() + "," + e.getY());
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

        frame.add(board, BorderLayout.CENTER);
        frame.add(bar, BorderLayout.NORTH);
        frame.add(status, BorderLayout.SOUTH);
        frame.setSize(320, 240);
        frame.setVisible(true);
    }
}
