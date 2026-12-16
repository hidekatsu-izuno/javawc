import java.text.BreakIterator;
import java.text.CharacterIterator;
import java.text.StringCharacterIterator;
import java.util.Locale;

public final class BreakIteratorProbe {
    private static final class WrappedIterator implements CharacterIterator {
        final StringCharacterIterator delegate;
        final int endpoint;

        WrappedIterator(StringCharacterIterator delegate) {
            this(delegate, 0);
        }

        WrappedIterator(StringCharacterIterator delegate, int endpoint) {
            this.delegate = delegate;
            this.endpoint = endpoint;
        }

        public char first() { return delegate.first(); }
        public char last() { return delegate.last(); }
        public char current() { return delegate.current(); }
        public char next() { return delegate.next(); }
        public char previous() { return delegate.previous(); }
        public char setIndex(int index) {
            if (index == getEndIndex()) {
                if (endpoint == 1) throw new IllegalArgumentException("end");
                if (endpoint == 2) return delegate.last();
                if (endpoint == 3) throw new IllegalStateException("end");
            }
            return delegate.setIndex(index);
        }
        public int getBeginIndex() { return delegate.getBeginIndex(); }
        public int getEndIndex() { return delegate.getEndIndex(); }
        public int getIndex() { return delegate.getIndex(); }
        public Object clone() {
            return new WrappedIterator((StringCharacterIterator) delegate.clone(), endpoint);
        }
    }

    private static void boundaries(String label, BreakIterator iterator, String text) {
        iterator.setText(text);
        StringBuilder forward = new StringBuilder();
        for (int p = iterator.first(); p != BreakIterator.DONE; p = iterator.next()) {
            forward.append(p).append(',');
        }
        StringBuilder backward = new StringBuilder();
        for (int p = iterator.last(); p != BreakIterator.DONE; p = iterator.previous()) {
            backward.append(p).append(',');
        }
        System.out.println(label + " " + forward + " " + backward);
    }

    private static void range(String label, BreakIterator iterator, CharacterIterator text) {
        iterator.setText(text);
        System.out.println(label + " set " + (iterator.getText() == text) + " "
            + text.getIndex() + " " + iterator.next(0) + " " + iterator.current());
        int begin = iterator.getText().getBeginIndex();
        int end = iterator.getText().getEndIndex();
        StringBuilder checks = new StringBuilder();
        for (int offset = begin; offset <= end; offset++) {
            iterator.first();
            checks.append(iterator.isBoundary(offset) ? 1 : 0);
            checks.append('/').append(iterator.current());
            iterator.first();
            checks.append('/').append(iterator.following(offset));
            iterator.first();
            checks.append('/').append(iterator.preceding(offset)).append(',');
        }
        System.out.println(label + " offsets " + checks);
        try {
            iterator.following(end + 1);
        } catch (IllegalArgumentException expected) {
            System.out.println(label + " invalid " + expected.getMessage());
        }
        iterator.first();
        System.out.println(label + " steps " + iterator.next(2) + " "
            + iterator.next(-1) + " " + iterator.next(1000) + " " + iterator.current()
            + " " + iterator.next(-1000) + " " + iterator.current());
        iterator.next(1);
        System.out.println(label + " max " + iterator.next(Integer.MAX_VALUE) + " " + iterator.current());
    }

    private static void changingInput() {
        BreakIterator words = BreakIterator.getWordInstance(Locale.ROOT);
        StringCharacterIterator source = new StringCharacterIterator("one two");
        words.setText(source);
        System.out.println("initial " + words.next());
        BreakIterator copy = (BreakIterator) words.clone();
        source.setText("twelve words!");
        System.out.println("replaced " + words.next() + "/" + words.last() + "/" + copy.next());
        ((StringCharacterIterator) words.getText()).setText("x yz");
        source.setIndex(2);
        System.out.println("cursor " + words.current() + "/" + words.next() + "/" + words.previous());
        source.setText("");
        System.out.println("empty " + words.next() + "/" + words.current());
        for (int policy = 1; policy <= 2; policy++) {
            CharacterIterator original = new WrappedIterator(
                    new StringCharacterIterator("__a b__", 2, 5, 3), policy);
            words.setText(original);
            CharacterIterator safe = words.getText();
            System.out.println("endpoint " + (safe == original) + "/" + words.first() + "/"
                    + words.last() + "/" + (int) safe.current() + "/" + safe.getIndex());
            CharacterIterator clone = (CharacterIterator) safe.clone();
            System.out.println("clone " + clone.previous() + "/" + clone.first() + "/"
                    + safe.getIndex() + "/" + words.previous() + "/" + words.next());
            try { safe.setIndex(6); }
            catch (IllegalArgumentException e) { System.out.println(e.getMessage()); }
        }
        try {
            words.setText(new WrappedIterator(new StringCharacterIterator("abc"), 3));
        } catch (IllegalStateException e) {
            System.out.println("propagated " + e.getMessage());
        }
    }

    private static void liveText() {
        StringCharacterIterator source = new StringCharacterIterator("ab cd");
        WrappedIterator wrapper = new WrappedIterator(source);
        BreakIterator words = BreakIterator.getWordInstance(Locale.ROOT);
        words.setText(wrapper);
        source.setText("a bcd");
        System.out.println("same length " + words.next() + "/" + words.next());
        source.setText("x z abc");
        System.out.println("longer " + words.last() + "/" + words.previous() + "/" + words.preceding(3));
        source.setText("a");
        System.out.println("shorter " + words.following(0) + "/" + words.next() + "/" + words.current());
        source.setText("");
        System.out.println("empty wrapper " + words.first() + "/" + words.next() + "/" + words.previous());
        StringBuilder large = new StringBuilder("##");
        for (int i = 0; i < 50; i++) large.append("A quick fox.  Go! 😀 ");
        for (int i = 0; i < 180; i++) large.append('w');
        large.append(" end##");
        String text = large.toString();
        for (BreakIterator it : new BreakIterator[] {
                words, BreakIterator.getLineInstance(Locale.US),
                BreakIterator.getSentenceInstance(Locale.US),
                BreakIterator.getCharacterInstance(Locale.US)}) {
            WrappedIterator live = new WrappedIterator(new StringCharacterIterator(text, 2, text.length() - 2, 2));
            it.setText(live);
            int forward = 1, backward = 1, offsets = 1;
            for (int p = it.first(); p != BreakIterator.DONE; p = it.next()) {
                forward = forward * 31 + p;
            }
            for (int p = it.last(); p != BreakIterator.DONE; p = it.previous()) {
                backward = backward * 31 + p;
            }
            for (int p = 2; p <= text.length() - 2; p += 11) {
                offsets = 31 * offsets + it.following(p);
                offsets = 31 * offsets + it.preceding(p);
                offsets = 31 * offsets + (it.isBoundary(p) ? 1 : 0);
            }
            System.out.println("live range " + forward + "/" + backward + "/" + offsets);
        }
    }

    private static void thaiRange(BreakIterator iterator, String phrase) {
        StringBuilder text = new StringBuilder("##");
        for (int i = 0; i < 64; i++) text.append(phrase);
        text.append("##");
        iterator.setText(new StringCharacterIterator(text.toString(), 2, text.length() - 2, 2));
        int count = 0, hash = 1;
        for (int p = iterator.first(); p != BreakIterator.DONE; p = iterator.next()) {
            count++;
            hash = hash * 31 + p;
        }
        System.out.println("thai range " + count + "/" + hash + "/" + iterator.previous());
    }

    public static void main(String[] args) {
        changingInput();
        liveText();
        String multilingual = "Cafe\u0301 12.5\r\n"
            + "\ud83c\uddef\ud83c\uddf5 \ud83d\udc69\u200d\ud83d\udcbb "
            + "\u0915\u094d\u0937 \u1112\u1161\u11ab \u3042\u30a4\u6f22. Go!  Yes?";
        Locale thai = new Locale("th", "TH");
        String thaiText = "\u0e20\u0e32\u0e29\u0e32\u0e44\u0e17\u0e22"
            + "\u0e22\u0e34\u0e19\u0e14\u0e35\u0e15\u0e49\u0e2d\u0e19\u0e23\u0e31\u0e1a";
        boundaries("character", BreakIterator.getCharacterInstance(Locale.ROOT), multilingual);
        boundaries("word", BreakIterator.getWordInstance(Locale.US), multilingual);
        System.out.println("rules " + BreakIterator.getWordInstance(Locale.ROOT));
        boundaries("line", BreakIterator.getLineInstance(Locale.JAPAN), multilingual);
        boundaries("sentence", BreakIterator.getSentenceInstance(Locale.ENGLISH), multilingual);
        boundaries("thai-word", BreakIterator.getWordInstance(thai), thaiText);
        boundaries("thai-line", BreakIterator.getLineInstance(thai), thaiText + " (" + thaiText + ")");
        thaiRange(BreakIterator.getWordInstance(thai), thaiText);
        thaiRange(BreakIterator.getLineInstance(thai), thaiText);
        boundaries("empty", BreakIterator.getWordInstance(Locale.ROOT), "");
        boundaries("surrogates", BreakIterator.getCharacterInstance(Locale.ROOT), "\ud800x\udc00\uffffz");

        String text = "##e\u0301 ff \ud83d\udcbb zz##";
        range("char-range", BreakIterator.getCharacterInstance(Locale.ROOT),
            new StringCharacterIterator(text, 2, text.length() - 2, 6));
        range("word-range", BreakIterator.getWordInstance(Locale.ROOT),
            new WrappedIterator(new StringCharacterIterator(text, 2, text.length() - 2, 6)));

        for (BreakIterator iterator : new BreakIterator[] {
            BreakIterator.getCharacterInstance(Locale.ROOT), BreakIterator.getWordInstance(Locale.ROOT)
        }) {
            iterator.setText("a\u0301 foo");
            iterator.first();
            BreakIterator clone = (BreakIterator) iterator.clone();
            System.out.println("clone " + (clone != iterator) + " " + clone.equals(iterator)
                + " " + (clone.hashCode() == iterator.hashCode()) + " "
                + (clone.getText() == iterator.getText()) + " " + clone.next() + " " + iterator.current());
        }

        StringCharacterIterator chars = new StringCharacterIterator("012345", 1, 5, 3);
        StringCharacterIterator clone = (StringCharacterIterator) chars.clone();
        System.out.println("chars " + (int) chars.current() + " " + (int) chars.first() + " "
            + (int) chars.previous() + " " + chars.getIndex() + " " + (int) chars.last() + " "
            + (int) chars.next() + " " + chars.getIndex() + " " + chars.equals(clone)
            + " " + (int) clone.current());
        clone.setText("");
        System.out.println("reset " + (int) clone.first() + " " + (int) clone.last() + " "
            + clone.getBeginIndex() + " " + clone.getEndIndex());
        try {
            chars.setIndex(0);
        } catch (IllegalArgumentException expected) {
            System.out.println("bad cursor " + expected.getMessage());
        }

        Locale[] available = BreakIterator.getAvailableLocales();
        boolean root = false;
        boolean us = false;
        for (Locale locale : available) {
            root |= locale.equals(Locale.ROOT);
            us |= locale.equals(Locale.US);
        }
        System.out.println("locales " + available.length + " " + root + " " + us);
    }
}
