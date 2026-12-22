package demo;

import java.awt.*;

public class BrowserCardLayout {
    public static void main(String[] args) {
        Frame frame = new Frame("Cards");
        CardLayout layout = new CardLayout(7, 4);
        Panel pages = new Panel(layout);
        Button next = new Button("Next");
        Button back = new Button("Back");
        Label state = new Label("Waiting");
        pages.add(next, "one");
        pages.add("two", back);
        if (!next.isVisible() || back.isVisible()) throw new AssertionError();
        Button replacement = new Button("Replacement");
        pages.add(replacement, "one");
        layout.show(pages, "one");
        if (next.isVisible() || !replacement.isVisible()) throw new AssertionError();
        pages.remove(replacement);
        if (!next.isVisible() || back.isVisible()) throw new AssertionError();
        layout.addLayoutComponent(next, "one");
        layout.first(pages);
        layout.previous(pages);
        layout.show(pages, "missing");
        if (next.isVisible() || !back.isVisible()) throw new AssertionError();
        layout.next(pages);
        if (!next.isVisible()) throw new AssertionError();
        layout.last(pages);
        if (!back.isVisible()) throw new AssertionError();
        layout.first(pages);
        next.addActionListener(e -> {
            layout.next(pages);
            state.setText("Second");
        });
        back.addActionListener(e -> {
            layout.previous(pages);
            state.setText("First");
        });
        Button jump = new Button("Jump");
        jump.addActionListener(e -> layout.show(pages, "two"));
        frame.add(state, BorderLayout.NORTH);
        frame.add(pages, BorderLayout.CENTER);
        frame.add(jump, BorderLayout.SOUTH);
        frame.setSize(320, 240);
        frame.setVisible(true);
    }
}
