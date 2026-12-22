import java.awt.*;
import java.awt.event.*;
import java.awt.font.TextHitInfo;
import java.awt.im.*;
import java.text.*;

public class AwtImeProbe implements InputMethodListener {
    public void inputMethodTextChanged(InputMethodEvent event) {
        System.out.println(event.paramString());
        event.consume();
    }
    public void caretPositionChanged(InputMethodEvent event) {
        System.out.println(event.paramString());
    }
    public static void main(String[] args) {
        Canvas target = new Canvas();
        System.out.println(target.getInputContext() == null);
        System.out.println(target.getInputMethodRequests() == null);
        System.out.println(InputContext.getInstance() != null);
        AwtImeProbe probe = new AwtImeProbe();
        target.addInputMethodListener(probe);
        InputMethodListener[] snapshot = target.getInputMethodListeners();
        AttributedCharacterIterator it = new AttributedString("!A日😀!").getIterator(null, 1, 5);
        TextHitInfo caret = TextHitInfo.leading(1);
        InputMethodEvent event = new InputMethodEvent(target, 1100, 77L, it, 2, caret, TextHitInfo.trailing(0));
        System.out.println(event.getWhen());
        System.out.println(event.getText() == it && event.getCaret() == caret && event.getSource() == target);
        System.out.println(event.getVisiblePosition().getInsertionIndex());
        System.out.println(event.getCommittedCharacterCount());
        System.out.println(event.isConsumed());
        target.dispatchEvent(event);
        System.out.println(event.isConsumed());
        System.out.println(it.getIndex());
        target.dispatchEvent(new InputMethodEvent(target, 1101, null, null));
        target.removeInputMethodListener(probe);
        System.out.println(snapshot[0] == probe && target.getInputMethodListeners().length == 0);
        for (int i = 0; i < 6; i++) {
            try {
                new InputMethodEvent(i == 0 ? null : target, i == 1 ? 1099 : i == 2 ? 1101 : 1100,
                        i == 3 ? null : it, i == 4 ? -1 : i == 5 ? 5 : 1, null, null);
                throw new AssertionError();
            } catch (IllegalArgumentException expected) {
                System.out.println(expected.getMessage());
            }
        }
        for (InputMethodHighlight h : new InputMethodHighlight[]{
                InputMethodHighlight.SELECTED_RAW_TEXT_HIGHLIGHT,
                InputMethodHighlight.UNSELECTED_RAW_TEXT_HIGHLIGHT,
                InputMethodHighlight.SELECTED_CONVERTED_TEXT_HIGHLIGHT,
                InputMethodHighlight.UNSELECTED_CONVERTED_TEXT_HIGHLIGHT,
                new InputMethodHighlight(true, 0, 9, null)}) {
            System.out.println(h.isSelected() + " " + h.getState() + " " + h.getVariation() + " " + (h.getStyle() == null));
        }
        try {
            new InputMethodHighlight(true, 2);
            throw new AssertionError();
        } catch (IllegalArgumentException expected) {
            System.out.println(expected.getMessage());
        }
        System.out.println(InputSubset.KANJI.toString());
        System.out.println(InputSubset.HALFWIDTH_KATAKANA.toString());
    }
}
