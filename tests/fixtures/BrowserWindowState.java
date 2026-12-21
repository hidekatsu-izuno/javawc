package demo;

import java.awt.*;
import java.awt.event.*;

public class BrowserWindowState extends WindowAdapter {
    private final Frame frame = new Frame("Window state");
    private final Label status = new Label("Waiting");
    private int icons, restores;

    public static void main(String[] args) { new BrowserWindowState().open(); }

    private void open() {
        frame.setLayout(new FlowLayout());
        frame.setBounds(90, 70, 420, 180);
        frame.setMinimumSize(new Dimension(320, 150));
        frame.setExtendedState(Frame.MAXIMIZED_HORIZ);
        frame.setState(Frame.ICONIFIED);
        if (frame.getExtendedState() != (Frame.MAXIMIZED_HORIZ | Frame.ICONIFIED))
            throw new AssertionError();
        frame.setState(Frame.NORMAL);
        if (frame.getExtendedState() != Frame.MAXIMIZED_HORIZ) throw new AssertionError();
        frame.setExtendedState(Frame.NORMAL);
        frame.addWindowListener(this);
        frame.addWindowStateListener(this);
        WindowStateListener[] copy = frame.getWindowStateListeners();
        copy[0] = null;
        if (frame.getWindowStateListeners()[0] != this) throw new AssertionError();
        frame.removeWindowStateListener(this);
        if (frame.getWindowStateListeners().length != 0) throw new AssertionError();
        frame.addWindowStateListener(this);
        Button width = new Button("Full width");
        width.addActionListener(e -> frame.setExtendedState(Frame.MAXIMIZED_HORIZ));
        Button size = new Button("Size");
        size.addActionListener(e -> status.setText(frame.getWidth() + "x" + frame.getHeight()));
        Button lock = new Button("Toggle resize");
        lock.addActionListener(e -> frame.setResizable(!frame.isResizable()));
        frame.add(width);
        frame.add(size);
        frame.add(lock);
        Button center = new Button("Center");
        center.addActionListener(e -> frame.setLocationRelativeTo(null));
        frame.add(center);
        Button bounds = new Button("Bounds");
        bounds.addActionListener(e -> status.setText(frame.getX() + "," + frame.getY() + " "
                + frame.getWidth() + "x" + frame.getHeight()));
        frame.add(bounds);
        frame.add(status);
        frame.setVisible(true);
    }

    public void windowClosing(WindowEvent e) { frame.dispose(); }

    public void windowIconified(WindowEvent e) {
        if (e.getID() != WindowEvent.WINDOW_ICONIFIED || frame.getState() != Frame.ICONIFIED)
            throw new AssertionError();
        icons++;
    }

    public void windowDeiconified(WindowEvent e) {
        if (e.getID() != WindowEvent.WINDOW_DEICONIFIED || frame.getState() != Frame.NORMAL)
            throw new AssertionError();
        restores++;
    }

    public void windowStateChanged(WindowEvent e) {
        if (e.getWindow() != frame || e.getID() != WindowEvent.WINDOW_STATE_CHANGED ||
                e.getNewState() != frame.getExtendedState() || e.getOldState() == e.getNewState())
            throw new AssertionError();
        status.setText(e.getOldState() + " to " + e.getNewState() + " counts " + icons + "/" + restores);
    }
}
