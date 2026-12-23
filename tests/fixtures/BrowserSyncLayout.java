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
            if (!frame.isValid() || !measure.isValid()) throw new AssertionError("initial validation");
            frame.setSize(440, 200);
            if (frame.isValid()) throw new AssertionError("resize");
            frame.validate();
            if (!frame.isValid()) throw new AssertionError("validation");
            int width = measure.getWidth();
            if (width <= 400 || layout.getLayoutDimensions()[0][0] != width)
                throw new AssertionError();
            measure.invalidate();
            if (frame.isValid() || measure.isValid()) throw new AssertionError("invalidation");
            measure.revalidate();
            if (!frame.isValid() || !measure.isValid()) throw new AssertionError("revalidation");
            frame.setSize(600, 200);
            frame.doLayout();
            if (measure.getWidth() != width + 160 ||
                layout.getLayoutDimensions()[0][0] != measure.getWidth())
                throw new AssertionError();
            Point pos = measure.getLocationOnScreen();
            Point accessible = measure.getAccessibleContext().getAccessibleComponent().getLocationOnScreen();
            if (!pos.equals(accessible) || pos == accessible) throw new AssertionError();
            java.awt.event.MouseEvent mouse = new java.awt.event.MouseEvent(
                    measure, 500, 77, 0, 7, 9, 1, false, 1);
            if (mouse.getXOnScreen() != pos.x + 7 || mouse.getYOnScreen() != pos.y + 9)
                throw new AssertionError();
            result.setText("Measured " + measure.getWidth() + " at " + pos.x + "," + pos.y);
        });
        frame.setSize(300, 200);
        frame.setVisible(true);
    }
}
