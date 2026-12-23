package demo;

import java.awt.*;
import java.io.*;

public class BrowserLayouts {
    static class Cell extends GridBagConstraints {
        private static final long serialVersionUID = 1L;
        int tag = 17;
    }

    static class Wheel implements java.awt.event.MouseWheelListener, Serializable {
        private static final long serialVersionUID = 1L;
        int turns;
        public void mouseWheelMoved(java.awt.event.MouseWheelEvent event) {
            turns += event.getWheelRotation();
        }
    }

    static class Steps implements LayoutManager {
        public void addLayoutComponent(String name, Component child) {}
        public void removeLayoutComponent(Component child) {}
        public Dimension minimumLayoutSize(Container p) { return new Dimension(90, 100); }
        public Dimension preferredLayoutSize(Container p) { return new Dimension(180, 160); }
        public void layoutContainer(Container p) {
            synchronized (p.getTreeLock()) {
                for (int i = 0; i < p.getComponentCount(); i++) {
                    Component child = p.getComponent(i);
                    if (child.getTreeLock() != p.getTreeLock()) throw new AssertionError();
                    child.setBounds(11 + i * 9, 8 + i * 26, 80 + p.getWidth() / 4, 21);
                }
            }
        }
    }

    static <T> T restored(Class<T> type, T value) throws Exception {
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        try (ObjectOutputStream out = new ObjectOutputStream(bytes)) {
            out.writeObject(value);
        }
        try (ObjectInputStream in = new ObjectInputStream(new ByteArrayInputStream(bytes.toByteArray()))) {
            return type.cast(in.readObject());
        }
    }

    public static void main(String[] args) throws Exception {
        Panel cells = restored(Panel.class, new Panel(new GridLayout(2, 5, 8, 6)));
        GridLayout grid = (GridLayout) cells.getLayout();
        if (grid.getRows() != 2 || grid.getColumns() != 5)
            throw new AssertionError();
        try {
            new GridLayout(0, 0);
            throw new AssertionError();
        } catch (IllegalArgumentException expected) {}
        GridLayout single = new GridLayout();
        try {
            single.setRows(0);
            throw new AssertionError();
        } catch (IllegalArgumentException expected) {}
        if (single.getRows() != 1 || single.getColumns() != 0) throw new AssertionError();
        Panel sizing = new Panel(new GridLayout(1, 0, 3, 2));
        Canvas first = new Canvas(), second = new Canvas();
        first.setPreferredSize(new Dimension(31, 19));
        second.setPreferredSize(new Dimension(22, 24));
        first.setMinimumSize(new Dimension(10, 5));
        second.setMinimumSize(new Dimension(12, 4));
        first.setComponentOrientation(ComponentOrientation.RIGHT_TO_LEFT);
        first.addMouseWheelListener(new Wheel());
        first.addMouseWheelListener(event -> {});
        BorderLayout initial = new BorderLayout();
        initial.addLayoutComponent(first, BorderLayout.CENTER);
        BorderLayout loadedBorder = restored(BorderLayout.class, initial);
        first = (Canvas) loadedBorder.getLayoutComponent(BorderLayout.CENTER);
        if (first.getComponentOrientation().isLeftToRight() || first.getMouseWheelListeners().length != 1
                || !first.getMinimumSize().equals(new Dimension(10, 5)))
            throw new AssertionError("restored canvas");
        first.dispatchEvent(new java.awt.event.MouseWheelEvent(first, 507, 1, 0, 7, 8, 1, false, 0, 3, -2));
        if (((Wheel) first.getMouseWheelListeners()[0]).turns != -2)
            throw new AssertionError("restored wheel listener");
        sizing.add(first);
        sizing.add(second);
        second.setVisible(false);
        sizing = restored(Panel.class, sizing);
        first = (Canvas) sizing.getComponent(0);
        second = (Canvas) sizing.getComponent(1);
        if (first.getParent() != sizing || second.getParent() != sizing || second.isVisible()
                || ((Wheel) first.getMouseWheelListeners()[0]).turns != -2)
            throw new AssertionError("restored panel");
        if (!sizing.getPreferredSize().equals(new Dimension(65, 24)) ||
                !sizing.getMinimumSize().equals(new Dimension(27, 5))) throw new AssertionError();
        sizing.setSize(104, 50);
        sizing.doLayout();
        if (second.getX() != 53 || second.getWidth() != 50 || second.getHeight() != 50)
            throw new AssertionError();
        sizing.setLayout(new FlowLayout(FlowLayout.LEFT, 2, 3));
        if (!sizing.getPreferredSize().equals(new Dimension(35, 25))) throw new AssertionError();
        sizing.doLayout();
        if (first.getX() != 2 || first.getY() != 3 || first.getWidth() != 31)
            throw new AssertionError();
        GridBagLayout bag = new GridBagLayout();
        sizing.setLayout(bag);
        Cell cell = new Cell();
        cell.fill = GridBagConstraints.HORIZONTAL;
        cell.weightx = 1;
        cell.insets = new Insets(0, 3, 0, 5);
        Cell loaded = restored(Cell.class, cell);
        bag.setConstraints(first, loaded);
        loaded.insets.left = 10;
        loaded.tag = 0;
        sizing.doLayout();
        if (first.getX() != 3 || first.getWidth() != 96 || ((Cell) bag.getConstraints(first)).tag != 17)
            throw new AssertionError("restored constraints");
        if (GraphicsEnvironment.isHeadless()) {
            System.out.println(grid.getHgap() + "," + grid.getVgap());
            return;
        }
        Frame frame = new Frame("Layouts");
        if (!(frame.getLayout() instanceof BorderLayout)) throw new AssertionError();
        BorderLayout border = restored(BorderLayout.class, new BorderLayout(4, 3));
        frame.setLayout(border);
        Label west = new Label("West edge");
        Label start = new Label("Start edge");
        Label state = new Label("Waiting");
        frame.add(BorderLayout.NORTH, state);
        cells.add(new Label("First"));
        cells.add(new Label("Second"));
        cells.add(new Label("Third"));
        cells.add(new Label("Fourth"));
        cells.add(new Label("Fifth"));
        frame.add(cells, BorderLayout.CENTER);
        Panel footer = new Panel(restored(FlowLayout.class, new FlowLayout(FlowLayout.RIGHT, 7, 4)));
        Button change = new Button("Two columns");
        change.addActionListener(e -> {
            if (cells.getLayout() == null) {
                Component front = cells.getComponent(0);
                cells.setComponentZOrder(front, cells.getComponentCount() - 1);
                if (cells.getComponentAt(15, 15) != cells.getComponent(0) || !front.isDisplayable())
                    throw new AssertionError("hit order");
                state.setText("Reordered");
                return;
            }
            if (cells.getLayout() instanceof Steps) {
                if (frame.getWidth() == 580) {
                    cells.setLayout(null);
                    for (Component child : cells.getComponents()) child.setBounds(10, 10, 100, 40);
                    try {
                        cells.setComponentZOrder(new Label("Detached"), 0);
                        throw new AssertionError("cross-window move");
                    } catch (IllegalArgumentException expected) {}
                    change.setLabel("Reorder");
                    state.setText("Overlapping");
                    return;
                }
                frame.setSize(580, 320);
                state.setText("Resized");
                return;
            }
            if (grid.getRows() == 0) {
                cells.getComponent(0).setPreferredSize(new Dimension(33, 44));
                cells.setLayout(new Steps());
                state.setText("Steps");
                change.setLabel("Widen");
                return;
            }
            frame.setComponentOrientation(ComponentOrientation.RIGHT_TO_LEFT);
            if (border.getLayoutComponent(frame, BorderLayout.EAST) != start ||
                    border.getLayoutComponent(frame, BorderLayout.WEST) != west)
                throw new AssertionError();
            change.setLabel("Custom");
            grid.setColumns(2);
            grid.setRows(0);
            grid.setHgap(12);
            state.setText("Changed");
        });
        footer.add(change);
        frame.add(footer, BorderLayout.PAGE_END);
        try {
            frame.add(new Label("Invalid"), "invalid");
            throw new AssertionError();
        } catch (IllegalArgumentException expected) {}
        if (frame.getComponentCount() != 3 || cells.getComponentCount() != 5)
            throw new AssertionError();
        frame.add(start, BorderLayout.LINE_START);
        frame.add(west, BorderLayout.WEST);
        if (border.getLayoutComponent(frame, BorderLayout.WEST) != start ||
                !BorderLayout.LINE_START.equals(border.getConstraints(start))) throw new AssertionError();
        frame.setSize(460, 320);
        frame.setVisible(true);
    }
}
