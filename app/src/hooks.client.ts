// Spouští se před vykreslením okna, aby hláška o chybě fungovala od začátku.
import { watchErrors } from "$lib/features/diagnostics/watch";

watchErrors();
