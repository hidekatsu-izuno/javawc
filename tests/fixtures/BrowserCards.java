package demo;

import java.awt.*;

public class BrowserCards {
    public static void main(String[] args) {
        Frame frame = new Frame("Pages");
        CardLayout layout = new CardLayout(4, 4);
        Panel cards = new Panel(layout);
        Label state = new Label("Waiting");
        Button next = new Button("Next");
        Button back = new Button("Back");
        Button jump = new Button("Jump");
        ScrollPane pane = new ScrollPane(ScrollPane.SCROLLBARS_AS_NEEDED);
        pane.getAccessibleContext().setAccessibleName("Document");
        pane.setSize(260, 110);
        Panel content = new Panel();
        content.setPreferredSize(new Dimension(520, 600));
        content.add(new Label("Page two"));
        pane.add(content);
        pane.getVAdjustable().addAdjustmentListener(e -> state.setText("Scroll " + e.getValue()));
        next.addActionListener(e -> {
            Point p = next.getLocation();
            p.x += cards.getX() + next.getWidth() / 2;
            p.y += cards.getY() + next.getHeight() / 2;
            if (next.getWidth() <= 0 || frame.getComponentAt(p) != cards ||
                    frame.findComponentAt(p) != next || frame.findComponentAt(-1, 0) != null)
                throw new AssertionError();
            layout.next(cards);
            if (cards.findComponentAt(next.getX(), next.getY()) == next) throw new AssertionError();
            state.setText("Second");
        });
        back.addActionListener(e -> {
            layout.previous(cards);
            state.setText("First");
        });
        jump.addActionListener(e -> {
            layout.show(cards, "document");
            pane.setScrollPosition(12, 180);
        });
        cards.add(next, "start");
        cards.add(pane, "document");
        Panel controls = new Panel();
        controls.add(back);
        controls.add(jump);
        controls.add(state);
        frame.add(cards, BorderLayout.CENTER);
        frame.add(controls, BorderLayout.SOUTH);
        frame.setSize(360, 220);
        frame.setVisible(true);
    }
}
