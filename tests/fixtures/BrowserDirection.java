package demo;

import java.awt.*;

public class BrowserDirection {
    static class Marker extends Label {
        private final int baseline;
        Marker(String text, int baseline) {
            super(text);
            this.baseline = baseline;
            setPreferredSize(new Dimension(76, 32));
        }
        public int getBaseline(int width, int height) { return baseline; }
    }

    public static void main(String[] args) {
        Frame frame = new Frame("Direction");
        GridBagLayout grid = new GridBagLayout();
        if (grid.getLayoutDimensions()[0].length != 0 || grid.getLayoutWeights()[1].length != 0)
            throw new AssertionError();
        frame.setLayout(grid);
        GridBagConstraints c = new GridBagConstraints();
        c.insets = new Insets(3, 5, 3, 5);
        c.fill = GridBagConstraints.HORIZONTAL;
        c.weightx = 0.75;
        TextField a = new TextField("Alpha");
        a.setPreferredSize(new Dimension(210, 36));
        a.setMinimumSize(new Dimension(70, 30));
        a.getAccessibleContext().setAccessibleName("Alpha");
        TextField b = new TextField("Beta");
        b.setPreferredSize(a.getPreferredSize());
        b.setMinimumSize(a.getMinimumSize());
        b.getAccessibleContext().setAccessibleName("Beta");
        frame.add(a, c);
        c.gridwidth = GridBagConstraints.REMAINDER;
        frame.add(b, c);

        c.weightx = 0;
        c.fill = GridBagConstraints.NONE;
        c.gridwidth = 1;
        c.anchor = GridBagConstraints.BASELINE_LEADING;
        frame.add(new Marker("Early", 12), c);
        c.anchor = GridBagConstraints.BASELINE_TRAILING;
        c.gridwidth = GridBagConstraints.REMAINDER;
        frame.add(new Marker("Late", 26), c);

        c.gridwidth = 1;
        c.anchor = GridBagConstraints.BASELINE;
        frame.add(new Label("Name"), c);
        c.gridwidth = GridBagConstraints.REMAINDER;
        Button flip = new Button("Switch");
        flip.setPreferredSize(new Dimension(76, 32));
        frame.add(flip, c);
        c.anchor = GridBagConstraints.LINE_START;
        frame.add(new Label("Start"), c);
        c.anchor = GridBagConstraints.WEST;
        frame.add(new Label("West"), c);
        flip.addActionListener(e -> {
            int[][] size = grid.getLayoutDimensions();
            double[][] weight = grid.getLayoutWeights();
            Point origin = grid.getLayoutOrigin();
            int w = size[0][0], h = size[1][0];
            if (size[0].length != 2 || size[1].length != 5 ||
                    weight[0][0] != 0.75 || weight[0][1] != 0.75 || weight[1][0] != 0)
                throw new AssertionError();
            Point cell = grid.location(origin.x, origin.y + h);
            int leftWidth = size[0][cell.x];
            if (cell.y != 1 || grid.location(origin.x + leftWidth, origin.y).x == cell.x ||
                    grid.location(origin.x + leftWidth - 1, origin.y).x != cell.x)
                throw new AssertionError();
            Rectangle bounds = new Rectangle();
            Point location = new Point();
            Dimension extent = new Dimension();
            if (a.getBounds(bounds) != bounds || a.getLocation(location) != location ||
                    a.getSize(extent) != extent || bounds.x != location.x || bounds.y != location.y ||
                    bounds.width != extent.width || bounds.height != extent.height ||
                    a.getX() != bounds.x || a.getY() != bounds.y ||
                    a.getWidth() != w - 10 || a.getHeight() != h - 6 ||
                    a.getPreferredSize().width != 210) throw new AssertionError();
            if (!a.contains(new Point(0, 0)) || a.contains(bounds.width, 0) || a.contains(0, bounds.height))
                throw new AssertionError();
            frame.setTitle("Grid " + w + "x" + h + " @ " + origin.x + "," + origin.y + " [" + cell.x + "]"
                    + " Alpha " + bounds.x + "," + bounds.y
                    + " " + bounds.width + "x" + bounds.height);
            size[0][0] = 0;
            weight[0][0] = 0;
            origin.y++;
            if (grid.getLayoutDimensions()[0][0] != w || grid.getLayoutWeights()[0][0] != 0.75 ||
                    grid.getLayoutOrigin().y == origin.y) throw new AssertionError();
            boolean rtl = frame.getComponentOrientation().isLeftToRight();
            frame.applyComponentOrientation(rtl ? ComponentOrientation.RIGHT_TO_LEFT : ComponentOrientation.LEFT_TO_RIGHT);
            if (a.getComponentOrientation() != frame.getComponentOrientation()) throw new AssertionError();
            frame.setSize(rtl ? 540 : 280, 320);
        });
        frame.setSize(280, 320);
        frame.setVisible(true);
    }
}
