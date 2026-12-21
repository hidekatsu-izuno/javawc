package demo;

import java.awt.*;

public class BrowserGridBag {
    public static void main(String[] args) {
        // Layout values must retain their standard runtime identities in browser mode.
        java.awt.geom.Dimension2D size = new Dimension();
        size.setSize(8.25, -3.75);
        if (!size.getClass().getName().equals("java.awt.Dimension") ||
                !size.equals(new Dimension(9, -3)) ||
                !Insets.class.getName().equals("java.awt.Insets")) throw new AssertionError();
        Frame frame = new Frame("GridBag");
        GridBagLayout layout = new GridBagLayout();
        frame.setLayout(layout);
        layout.columnWidths = new int[] { 60, 80 };
        layout.rowWeights = new double[] { 0, 1, 0 };

        GridBagConstraints c = new GridBagConstraints();
        c.insets = new Insets(4, 8, 4, 8);
        c.fill = GridBagConstraints.HORIZONTAL;
        c.weightx = 1;
        TextField first = new TextField("First", 6);
        first.getAccessibleContext().setAccessibleName("First");
        frame.add(first, c);

        c.weightx = 2;
        c.gridwidth = GridBagConstraints.REMAINDER;
        c.insets.left = 12;
        TextField last = new TextField("Last", 6);
        last.getAccessibleContext().setAccessibleName("Last");
        frame.add(last, c);

        GridBagConstraints copy = layout.getConstraints(first);
        if (copy.insets.left != 8 || copy.weightx != 1) throw new AssertionError();
        copy.insets.left = 99;
        if (layout.getConstraints(first).insets.left != 8) throw new AssertionError();

        c.insets.left = 8;
        c.fill = GridBagConstraints.BOTH;
        c.weightx = 0;
        Label result = new Label("Waiting");
        frame.add(result, c);

        Button resize = new Button("Resize");
        c.fill = GridBagConstraints.NONE;
        c.anchor = GridBagConstraints.LINE_END;
        c.ipadx = 12;
        layout.setConstraints(resize, c);
        frame.add(resize);
        resize.addActionListener(e -> {
            frame.setSize(750, 260);
            GridBagConstraints changed = layout.getConstraints(resize);
            changed.anchor = GridBagConstraints.LINE_START;
            layout.setConstraints(resize, changed);
            result.setText(first.getText() + " " + last.getText());
        });
        frame.setSize(600, 220);
        frame.setVisible(true);
    }
}
