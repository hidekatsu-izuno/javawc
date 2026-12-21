package demo;

import java.awt.*;

public class BrowserLayouts {
    public static void main(String[] args) {
        GridLayout grid = new GridLayout(2, 5, 8, 6);
        Panel cells = new Panel(grid);
        if (cells.getLayout() != grid || grid.getRows() != 2 || grid.getColumns() != 5)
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
        if (GraphicsEnvironment.isHeadless()) {
            System.out.println(grid.getHgap() + "," + grid.getVgap());
            return;
        }
        Frame frame = new Frame("Layouts");
        if (!(frame.getLayout() instanceof BorderLayout)) throw new AssertionError();
        frame.setLayout(new BorderLayout(4, 3));
        Label state = new Label("Waiting");
        frame.add(BorderLayout.NORTH, state);
        cells.add(new Label("First"));
        cells.add(new Label("Second"));
        cells.add(new Label("Third"));
        cells.add(new Label("Fourth"));
        cells.add(new Label("Fifth"));
        frame.add(cells, BorderLayout.CENTER);
        Panel footer = new Panel(new FlowLayout(FlowLayout.RIGHT, 7, 4));
        Button change = new Button("Two columns");
        change.addActionListener(e -> {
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
        frame.setSize(460, 320);
        frame.setVisible(true);
    }
}
