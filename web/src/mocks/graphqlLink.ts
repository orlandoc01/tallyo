import { graphql } from 'msw'

export const api = graphql.link(`${import.meta.env.BASE_URL}query`)
