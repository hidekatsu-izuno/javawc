import java.awt.*;

public class AwtLayoutSizeProbe {
    static class Padded extends Panel {
        Padded(LayoutManager layout) { super(layout); }
        public Insets getInsets() { return new Insets(1, 2, 3, 4); }
    }
    static class Item extends Canvas {
        final int baseline;
        Item(int width, int height, int baseline) {
            this.baseline = baseline;
            setMinimumSize(new Dimension(width / 2, height / 2));
            setPreferredSize(new Dimension(width, height));
        }
        public int getBaseline(int w, int h) { return Math.min(h, baseline); }
    }
    static class Custom extends FlowLayout {
        Dimension preferred = new Dimension(88, 42);
        public Dimension preferredLayoutSize(Container c) { return preferred; }
        public Dimension minimumLayoutSize(Container c) { return new Dimension(20, 30); }
    }
    static void report(Panel panel) {
        LayoutManager layout = panel.getLayout();
        System.out.println(panel.getPreferredSize() + " " + panel.getMinimumSize());
        System.out.println(layout.preferredLayoutSize(panel) + " " + layout.minimumLayoutSize(panel));
    }
    static void basic(LayoutManager layout) {
        Panel p = new Padded(layout);
        report(p);
        p.add("first", new Item(31, 14, 12));
        p.add("second", new Item(24, 26, 4));
        Item last = new Item(55, 23, 19);
        p.add("last", last);
        last.setVisible(false);
        report(p);
        p.setPreferredSize(new Dimension(3, 4));
        p.setMinimumSize(new Dimension(1, 2));
        report(p);
        p.setPreferredSize(null);
        p.setMinimumSize(null);
        last.setVisible(true);
        report(p);
    }
    static class Manual implements LayoutManager {
        public void addLayoutComponent(String name, Component child) {
            System.out.println("add " + name + " " + child.getParent().getComponentCount());
        }
        public void removeLayoutComponent(Component child) {
            System.out.println("remove " + (child.getParent() != null));
        }
        public Dimension preferredLayoutSize(Container p) { return new Dimension(45, 30); }
        public Dimension minimumLayoutSize(Container p) { return new Dimension(10, 5); }
        public void layoutContainer(Container p) {
            for (int i = 0; i < p.getComponentCount(); i++)
                p.getComponent(i).setBounds(i * 5, 4, p.getWidth() / 2, p.getHeight() - 8);
        }
    }
    static class Manual2 extends Manual implements LayoutManager2 {
        public void addLayoutComponent(Component child, Object value) {
            System.out.println("object " + value + " " + child.getParent().getComponentCount());
        }
        public void invalidateLayout(Container p) { System.out.println("invalidate"); }
        public float getLayoutAlignmentX(Container p) { return 0.25f; }
        public float getLayoutAlignmentY(Container p) { return 0.75f; }
        public Dimension maximumLayoutSize(Container p) { return new Dimension(300, 500); }
    }
    static void manual(LayoutManager layout) {
        Panel p = new Panel(layout);
        p.setSize(140, 66);
        p.add(new Canvas());
        p.add("named", new Canvas());
        p.add(new Canvas(), Integer.valueOf(7));
        p.invalidate();
        p.doLayout();
        System.out.println(p.getComponent(2).getBounds());
        report(p);
        p.remove(1);
        p.removeAll();
    }
    public static void main(String[] args) {
        manual(new Manual());
        manual(new Manual2());
        FlowLayout flow = new FlowLayout(FlowLayout.TRAILING, 7, 3);
        basic(flow);
        flow.setAlignOnBaseline(true);
        System.out.println(flow.getAlignOnBaseline());
        basic(flow);
        basic(new GridLayout(2, 8, 3, 5));
        basic(new GridLayout(0, 2, 4, 2));
        basic(new CardLayout(4, 7));
        Panel border = new Padded(new BorderLayout(5, 3));
        border.add(new Item(30, 16, 4), BorderLayout.WEST);
        border.add(new Item(111, 12, 8), BorderLayout.PAGE_START);
        border.add(new Item(35, 18, 9));
        Item south = new Item(80, 21, 1);
        border.add(south, BorderLayout.SOUTH);
        report(border);
        south.setVisible(false);
        report(border);
        Panel outer = new Panel();
        outer.add(border);
        report(outer);

        GridBagLayout bag = new GridBagLayout();
        Panel p = new Padded(bag);
        GridBagConstraints c = new GridBagConstraints();
        c.insets = new Insets(1, 2, 3, 4);
        c.ipadx = 5;
        c.ipady = 3;
        c.weightx = 1;
        p.add(new Item(14, 8, 1), c);
        c.gridwidth = GridBagConstraints.REMAINDER;
        c.weightx = 2;
        p.add(new Item(20, 13, 1), c);
        c.gridwidth = 2;
        c.gridheight = 2;
        p.add(new Item(93, 22, 1), c);
        report(p);
        bag.columnWidths = new int[]{60, 80, 15};
        bag.rowHeights = new int[]{42, 10, 8};
        bag.columnWeights = new double[]{1, 2, 0};
        report(p);
        Custom custom = new Custom();
        Panel test = new Panel(custom);
        test.getPreferredSize().width = 0;
        report(test);
    }
}
