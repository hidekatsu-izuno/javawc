package demo;

import java.awt.*;

public class BrowserPointer {
    private static String xy(Point p) {
        return p == null ? "-" : p.x + "," + p.y;
    }

    public static void main(String[] args) {
        Frame frame = new Frame("Pointer");
        frame.setUndecorated(true);
        frame.setLayout(null);
        frame.setBounds(40, 60, 500, 180);
        Button button = new Button("Sample");
        button.setBounds(20, 10, 100, 40);
        Label label = new Label("Waiting");
        label.setBounds(10, 90, 470, 40);
        frame.add(button);
        frame.add(label);
        button.addActionListener(e -> {
            PointerInfo info = MouseInfo.getPointerInfo();
            if (info == null) {
                label.setText("Outside");
                return;
            }
            if (info.getDevice() != GraphicsEnvironment.getLocalGraphicsEnvironment()
                    .getDefaultScreenDevice()) throw new AssertionError();
            Point location = info.getLocation();
            location.x = -1;
            label.setText(MouseInfo.getNumberOfButtons() + " " + xy(info.getLocation())
                    + " " + xy(button.getMousePosition()) + " " + xy(frame.getMousePosition())
                    + " " + xy(frame.getMousePosition(true)) + " " + xy(frame.getMousePosition(false))
                    + " " + xy(label.getMousePosition()));
        });
        frame.setVisible(true);
    }
}
