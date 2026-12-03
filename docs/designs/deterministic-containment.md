# Especificación de Diseño: Contención Mecánica y Harness de Ingeniería Anti-Slop (Tesis Lauren Tan)

> **Documento:** `docs/designs/deterministic-containment.md`  
> **Referencia:** Tesis *"All Code Is Slop (Except Mine)"* — Lauren Tan (AI Engineer Code Summit)  
> **Estado:** Aprobado para Implementación v1.0  
> **Fecha:** 24 de Noviembre de 2026  
> **Área:** Arquitectura de Ejecución, QA Mecánico, Refinamiento y AI FinOps  

---

## 1. Resumen Ejecutivo y Tesis Fundamental

Los Modelos de Lenguaje de Gran Escala (LLMs) son esencialmente **motores de predicción estadística y replicadores de patrones**. Cuando se enfrentan a un repositorio de código que contiene deuda técnica, tipos difusos o inconsistencias estilísticas, los agentes multiplican y aceleran la degradación del código (*slop*).

La práctica ingenieril convencional de intentar corregir a los agentes agregando instrucciones o reprimendas textuales en archivos Markdown (`AGENTS.md`, `CLAUDE.md`, prompts del sistema) **fracasa a escala**, produciendo:
1. Desatención por saturación de contexto (*attention dilution*).
2. Deriva probabilística y reaparición de los mismos errores en sprints futuros.
3. Gasto descontrolado de tokens de auditoría semántica en revisiones subjetivas (un LLM intentando revisar el código de otro LLM).

**Tesis de Contención Mecánica:**
> *"Si un patrón de código o comportamiento es defectuoso, debe hacerse mecánicamente imposible de compilar o validar en el compilador, linter o AST del proyecto. La confianza en los agentes no se pide por prosa; se contiene mediante oráculos deterministas."*

---

## 2. La Pirámide Invertida de la Confianza

```text
               ▲
              ▲ ▲             [ CÚSPIDE: Directivas Estratégicas en Prosa ]
             ▲   ▲            (Instrucciones de alto nivel, mínimo texto)
            ▲▲▲▲▲▲▲
           ▲       ▲          [ CUERPO: Verificación Automatizada & AVR ]
          ▲         ▲         (Property testing, mutation testing, tests de integración)
         ▲▲▲▲▲▲▲▲▲▲▲▲▲
        ▲             ▲       [ BASE: Restricciones Duras en Código & AST ]
       ▲               ▲      (Tipos fuertes, linters implacables, APIs de espacio negativo)
      ▲▲▲▲▲▲▲▲▲▲▲▲▲▲▲▲▲▲▲
```

### 2.1. Nivel 1 (La Base) — Restricciones Duras en Código y AST
- **Prohibición de "Prose Scolding":** No se añaden reglas de comportamiento que un compilador o linter estático pueda hacer cumplir.
- **Tipado Fuerte y APIs de Espacio Negativo:** Las firmas de las funciones, los tipos de datos y los contratos impiden estados inválidos en tiempo de compilación. Las APIs se diseñan para que sea difícil usarlas mal y fácil usarlas bien.
- **Linters Implacables:** Warnings tratados como errores fatales (`-D warnings`, `swiftlint --strict`, `eslint --max-warnings=0`). Si el código falla la comprobación estática local, se aborta inmediatamente antes de cualquier paso posterior.

### 2.2. Nivel 2 (El Cuerpo) — Verificación Automatizada y Presupuesto AVR
- **Adversarial Verification Ratio (AVR):** Métrica fundamental de AI FinOps. En un sistema robusto asistido por agentes, **el 80% del presupuesto de cómputo y tokens debe destinarse a la verificación, prueba y destrucción del código**, y solo el **20% a la generación inicial**.
- **Oráculos Deterministas vs Auditoría Semántica:** Sustitución de revisiones discursivas LLM-vs-LLM por suites de pruebas de propiedades (*property-based testing*), aserciones de invariantes y pruebas de mutación livianas (*mutation gates*).
- **Falsedad de Tests:** Verificación activa de que los tests generados por el agente no sean tautológicos (validar que fallen en rojo ante mutaciones controladas).

### 2.3. Nivel 3 (La Cúspide) — Directivas Estratégicas en Prosa
- El contexto provisto al agente se mantiene compacto, enfocado exclusivamente en la intención de negocio, restricciones de dominio no mecanizables y criterios de aceptación funcionales.

---

## 3. Pilares de Integración en la Arquitectura de OrqestrAI

```mermaid
flowchart TD
    subgraph Refinement["Refinement Studio (Arquitectura)"]
        A[Arquitecto Humano / Elephant] --> B[Definición de Espacio Negativo]
        B --> C[Restricciones AST & Linter Rules del Worktree]
    end

    subgraph Execution["Harness de Ejecución (Agente Dev)"]
        C --> D[Generación de Código 20% Tokens]
        D --> E{Gate 1: Compilador & Linter Estricto}
        E -- Fallo --> D
        E -- Éxito --> F{Gate 2: Oráculos & Property Tests}
        F -- Fallo --> D
    end

    subgraph Verification["Compuerta QA & FinOps"]
        F -- Éxito --> G[Medición Métrica AVR > 3.0]
        G --> H[Revisión del PO en Sprint Review]
    end

    subgraph Gardening["Software Gardening (Anti-Rot)"]
        H -- Falla Sensorial --> I[Conversión a Failing Oracle]
        I --> J[Test en Rojo Permanente en Repositorio]
        K[Daemon Gardener] --> L[Podado de Código Muerto & Tipos Redundantes]
    end
```

### 3.1. Gobernanza de Espacio Negativo en Refinement Studio
Durante las sesiones de refinamiento con el Elephant (`src/refinement/coordinator.rs`):
1. El Arquitecto no solo define qué debe hacer el código, sino las **Restricciones de Espacio Negativo**:
   - Ejemplos: *"Prohibido invocar llamadas síncronas en el pipeline de audio"*, *"Prohibido el uso de variables mutables globales"*, *"Prohibida la importación de librerías externas para persistencia"*.
2. Al crearse el worktree de la historia, el daemon inyecta o activa reglas de comprobación estática correspondientes que rechazan la compilación en caso de infracción.

### 3.2. Oráculos Deterministas en el Pipeline de QA
En `src/runner/dispatcher.rs` y el protocolo MCP (`src/mcp/mod.rs`):
- Una historia **no puede pasar al estado `qa` ni `review`** si:
  1. El linter del lenguaje genera alguna advertencia o error.
  2. La suite de pruebas no ejecuta y valida los criterios de aceptación con aserciones formales.
  3. No se ha demostrado que los tests fallan ante la ausencia de la implementación (*failing oracle*).

### 3.3. FinOps: Métrica AVR (Adversarial Verification Ratio)
Extensión de la telemetría de costos en `src/db/repo.rs` y el frontend (`CostAnalytics.svelte`):
$$\text{AVR} = \frac{\text{Tokens y Ejecuciones en Verificación / Testing}}{\text{Tokens y Ejecuciones en Generación de Código}}$$
- Un ratio $\text{AVR} < 2.0$ activa una alerta de riesgo de slop en el dashboard del sprint.

### 3.4. Compilador Inverso de Incidentes (Del PO al Test en Rojo)
Cuando el Product Owner reporta un defecto de experiencia en el Sprint Review (`ReviewsView.svelte`):
- En lugar de simplemente agregar un texto de regaño o aclaración en la descripción de la historia, el flujo de trabajo de OrqestrAI genera automáticamente un **Failing Oracle**:
  1. Se instancia un test reproducible en rojo que replica la condición de fallo reportada por el PO.
  2. La historia de remediación solo se considera `ready` cuando el test en rojo está commiteado, y solo alcanza `done` cuando el test pasa a verde mecánicamente.

### 3.5. Daemon 'Software Gardener' (Anti-Rot)
Un daemon en reposo (`src/runner/supervisor.rs`) que se ejecuta de manera programada:
- Identifica y elimina código muerto, funciones no referenciadas y tipos redundantes acumulados entre sprints.
- Mantiene el sustrato del repositorio limpio, reduciendo el ruido de contexto para los agentes y previniendo la degradación del código base.

---

## 4. Matriz de Contención Determinista vs Enfoque Convencional

| Dimensión | Enfoque Convencional (Prose-Heavy) | Contención Mecánica OrqestrAI (Lauren Tan) |
| :--- | :--- | :--- |
| **Corrección de Errores** | Se añade una nota en `AGENTS.md` o el prompt. | Se escribe una regla de linter, restricción de tipo o test de regresión. |
| **Gasto de Tokens** | 80% en generación de código, 20% en revisión discursiva. | 20% en generación, 80% en verificación destructiva y oráculos (AVR). |
| **Gobernanza de Calidad** | Auditoría semántica LLM-vs-LLM (subjetiva). | Compiladores, analizadores de AST y oráculos de propiedades (deterministas). |
| **Espacio de Diseño** | Prompt libre con directivas permisivas. | Contratos de espacio negativo que imposibilitan caminos inválidos. |
| **Mantenimiento** | Crecimiento descontrolado de parches y excepciones. | Poda continua por el daemon Software Gardener. |

---

## 5. Referencias y Archivos de Implementación
- [architecture.md](architecture.md): Principio #6 del sistema.
- [agentic-engineering-harness-v2.md](agentic-engineering-harness-v2.md): Roadmap técnico y fases de entrega.
