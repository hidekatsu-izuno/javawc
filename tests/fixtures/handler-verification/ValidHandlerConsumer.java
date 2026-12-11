package handlerverification;

public final class ValidHandlerConsumer {
    public static int parse() {
        try {
            throw new ValidHandler();
        } catch (ValidHandler failure) {
            return 7;
        }
    }
}

final class ValidHandler extends RuntimeException {
    static {
        PreparationVerificationProbe.handlerInitialized();
    }
}
