package demo;

import java.awt.*;
import java.awt.event.*;

public class BrowserWindowState extends WindowAdapter {
    private final Frame frame = new Frame("Window state");
    private final Label status = new Label("Waiting");
    private int icons, restores;

    public static void main(String[] args) { new BrowserWindowState().open(); }

    private void open() {
        if (frame.isDisplayable() || frame.isUndecorated() || frame.getOpacity() != 1f)
            throw new AssertionError();
        try {
            frame.setOpacity(.5f);
            throw new AssertionError();
        } catch (IllegalComponentStateException expected) {}
        Frame bare = new Frame("Tool palette");
        bare.setUndecorated(true);
        bare.setOpacity(.75f);
        try {
            bare.setOpacity(1.1f);
            throw new AssertionError();
        } catch (IllegalArgumentException expected) {}
        try {
            bare.setUndecorated(false);
            throw new AssertionError();
        } catch (IllegalComponentStateException expected) {}
        bare.setLayout(new FlowLayout());
        Button dismiss = new Button("Dismiss palette");
        dismiss.addActionListener(e -> bare.dispose());
        bare.add(dismiss);
        bare.pack();
        if (!bare.isDisplayable() || !dismiss.isDisplayable() || dismiss.isShowing()) throw new AssertionError();
        try {
            bare.setUndecorated(true);
            throw new AssertionError();
        } catch (IllegalComponentStateException expected) {}
        bare.setBounds(560, 30, 210, 90);
        bare.setVisible(true);
        bare.setVisible(false);
        if (!bare.isDisplayable() || dismiss.isShowing()) throw new AssertionError();
        bare.dispose();
        if (bare.isDisplayable() || dismiss.isDisplayable()) throw new AssertionError();
        bare.setOpacity(1);
        bare.setUndecorated(false);
        bare.setUndecorated(true);
        bare.setOpacity(.75f);
        Window child = new Window(frame);
        child.getAccessibleContext().setAccessibleName("Overlay");
        child.setBounds(560, 140, 210, 70);
        child.setOpacity(.5f);
        child.add(new Label("Overlay text"));
        Dialog dialog = new Dialog((Window)frame, "Notice");
        dialog.setUndecorated(true);
        dialog.setOpacity(.875f);
        dialog.setBounds(560, 230, 210, 85);
        dialog.add(new Label("Alert"));
        if (child.getParent() != frame || child.getOwner() != frame || child.getOpacity() != .5f ||
                !dialog.isUndecorated() || bare.getOpacity() != .75f) throw new AssertionError();
        Window nested = new Window(child);
        frame.setAlwaysOnTop(true);
        if (!child.isAlwaysOnTop() || !nested.isAlwaysOnTop() || !dialog.isAlwaysOnTop()
                || bare.isAlwaysOnTop()) throw new AssertionError();
        frame.toBack();
        if (child.isAlwaysOnTop() || nested.isAlwaysOnTop() || dialog.isAlwaysOnTop())
            throw new AssertionError();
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
        Button show = new Button("Palettes");
        show.addActionListener(e -> {
            bare.setVisible(true);
            child.setVisible(true);
            dialog.setVisible(true);
            if (!dismiss.isShowing() || !dialog.isDisplayable()) throw new AssertionError();
        });
        frame.add(show);
        frame.add(status);
        frame.setVisible(true);
        child.setVisible(true);
        frame.setVisible(false);
        if (child.isVisible() || !child.isDisplayable()) throw new AssertionError();
        frame.setVisible(true);
        if (!child.isShowing() || dialog.isVisible()) throw new AssertionError();
        child.setVisible(false);
        frame.setVisible(false);
        frame.setVisible(true);
        if (child.isVisible()) throw new AssertionError();
        frame.dispose();
        if (child.isDisplayable() || dialog.isDisplayable() || width.isDisplayable())
            throw new AssertionError();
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
