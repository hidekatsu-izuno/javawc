package demo;

import java.awt.*;
import java.awt.image.BufferStrategy;

public class BrowserBuffers {
    static void fill(BufferStrategy strategy, Color color) {
        Graphics g = strategy.getDrawGraphics();
        g.setColor(color);
        g.fillRect(0, 0, 240, 140);
        g.dispose();
    }

    public static void main(String[] args) throws Exception {
        Frame frame = new Frame("Buffers");
        frame.setUndecorated(true);
        frame.setLayout(null);
        frame.setBounds(25, 25, 240, 140);
        Canvas board = new Canvas();
        board.setBounds(5, 5, 64, 32);
        Button button = new Button("Next");
        button.setBounds(10, 70, 90, 35);
        Label label = new Label("Waiting");
        label.setBounds(105, 70, 120, 35);
        frame.add(board);
        frame.add(button);
        frame.add(label);
        try { board.createBufferStrategy(2); throw new AssertionError(); }
        catch (IllegalStateException expected) {}
        frame.setVisible(true);
        frame.createBufferStrategy(2);
        fill(frame.getBufferStrategy(), Color.CYAN);
        frame.getBufferStrategy().show();
        ImageCapabilities soft = new ImageCapabilities(false);
        BufferCapabilities caps = new BufferCapabilities(soft, soft, null);
        try {
            board.createBufferStrategy(2, new BufferCapabilities(soft, soft,
                    BufferCapabilities.FlipContents.COPIED));
            throw new AssertionError();
        } catch (AWTException expected) {}
        try {
            board.createBufferStrategy(2, new BufferCapabilities(soft, new ImageCapabilities(true), null));
            throw new AssertionError();
        } catch (AWTException expected) {}
        board.createBufferStrategy(2, caps);
        BufferStrategy pair = board.getBufferStrategy();
        if (pair.getCapabilities() != caps || pair.contentsLost()) throw new AssertionError();
        fill(pair, Color.RED);
        pair.show();
        fill(pair, Color.BLUE);
        button.addActionListener(e -> {
            if (label.getText().equals("Waiting")) {
                pair.show();
                label.setText("Blue");
            } else if (label.getText().equals("Blue")) {
                board.createBufferStrategy(3);
                pair.dispose();
                BufferStrategy triple = board.getBufferStrategy();
                fill(triple, Color.GREEN);
                triple.show();
                label.setText("Queued");
            } else if (label.getText().equals("Queued")) {
                board.getBufferStrategy().show();
                label.setText("Green");
            } else if (label.getText().equals("Green")) {
                board.setSize(72, 36);
                BufferStrategy triple = board.getBufferStrategy();
                fill(triple, Color.YELLOW);
                if (!triple.contentsRestored()) throw new AssertionError();
                fill(triple, Color.YELLOW);
                if (triple.contentsRestored()) throw new AssertionError();
                triple.show();
                triple.show();
                label.setText("Resized");
            } else {
                board.getBufferStrategy().dispose();
                frame.getBufferStrategy().dispose();
                if (frame.getBufferStrategy() != null || board.getBufferStrategy() != null)
                    throw new AssertionError();
                board.createBufferStrategy(1);
                fill(board.getBufferStrategy(), Color.MAGENTA);
                label.setText("Single");
            }
        });
    }
}
