package demo;

import java.awt.*;

public class BrowserSyncLayout {
    public static void main(String[] args) {
        Frame frame = new Frame("Layout");
        GridBagLayout layout = new GridBagLayout();
        frame.setLayout(layout);
        GridBagConstraints c = new GridBagConstraints();
        c.weightx = 1;
        c.fill = GridBagConstraints.HORIZONTAL;
        c.gridwidth = GridBagConstraints.REMAINDER;
        Button measure = new Button("Measure");
        Label result = new Label("Waiting");
        frame.add(measure, c);
        frame.add(result, c);
        measure.addActionListener(e -> {
            frame.setSize(440, 200);
            frame.validate();
            int width = measure.getWidth();
            if (width <= 400 || layout.getLayoutDimensions()[0][0] != width)
                throw new AssertionError();
            frame.setSize(600, 200);
            frame.doLayout();
            if (measure.getWidth() != width + 160 ||
                layout.getLayoutDimensions()[0][0] != measure.getWidth())
                throw new AssertionError();
            result.setText("Measured " + measure.getWidth());
        });
        frame.setSize(300, 200);
        frame.setVisible(true);
    }
}
