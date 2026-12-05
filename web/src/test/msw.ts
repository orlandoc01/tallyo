import { graphql, HttpResponse } from 'msw'
import { transactionsConnection } from '../mocks/handlers'
import { server } from '../mocks/server'
import type { TransactionsInput } from '../types/graphql'

type Data = Record<string, unknown>
type CapturedVariables<T extends Data> = Data & { input?: T }

export function mockQuery(name: string, data: Data) {
  server.use(graphql.link('/query').query(name, () => HttpResponse.json({ data })))
}

export function mockMutation(name: string, data: Data) {
  server.use(graphql.link('/query').mutation(name, () => HttpResponse.json({ data })))
}

export function deferred() {
  let resolve!: () => void
  const promise = new Promise<void>((done) => {
    resolve = done
  })

  return {
    resolve,
    wait: () => promise,
  }
}

export function paginateTransactions(first: number, laterPageGate?: { wait: () => Promise<void> }) {
  const requests: Array<string | null> = []
  server.use(graphql.link('/query').query('Transactions', async ({ variables }) => {
    const input = variables.input as TransactionsInput
    requests.push(input.after ?? null)
    if (input.after) await laterPageGate?.wait()
    return HttpResponse.json({ data: { transactions: transactionsConnection({ ...input, first }) } })
  }))
  return requests
}

export function captureQuery(name: string, data: Data | ((calls: number) => Data)) {
  let calls = 0
  let variables: Data | undefined

  server.use(
    graphql.link('/query').query<Data, Data>(name, ({ variables: nextVariables }) => {
      calls += 1
      variables = nextVariables
      return HttpResponse.json({ data: typeof data === 'function' ? data(calls) : data })
    }),
  )

  return {
    get calls() { return calls },
    get variables() { return variables },
  }
}

export function mockGraphqlError(
  name: string,
  message: string,
  options: { kind?: 'query' | 'mutation'; status?: number } = {},
) {
  const responseOptions = options.status === undefined ? undefined : { status: options.status }

  if (options.kind === 'mutation') {
    server.use(graphql.link('/query').mutation(name, () => HttpResponse.json({ errors: [{ message }] }, responseOptions)))
    return
  }

  server.use(graphql.link('/query').query(name, () => HttpResponse.json({ errors: [{ message }] }, responseOptions)))
}

export function captureMutation<T extends Data = Data>(name: string, data: Data) {
  let variables: CapturedVariables<T> | undefined
  let calls = 0

  server.use(
    graphql.link('/query').mutation<Data, CapturedVariables<T>>(name, ({ variables: nextVariables }) => {
      variables = nextVariables
      calls += 1
      return HttpResponse.json({ data })
    }),
  )

  return {
    get calls() {
      return calls
    },
    get variables() {
      return variables
    },
    get input() {
      return variables?.input
    },
    get called() {
      return variables !== undefined
    },
  }
}
